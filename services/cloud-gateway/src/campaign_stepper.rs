//! Multi-Speed Sub-Stepped Campaign Integrator (`30s` / `300s` / `1800s` / `Auto-Adaptive`, `D-035`).

pub use crate::doctrine_bridge::plan_single_faction_c2;
use crate::{
    coalition_aar::{build_side_analytical_inputs, SideAnalyticalBuildCtx},
    coalition_types::RflexModifierState,
    security_competition::SidePostureDiagnosticDto,
    theater_catalog::{TheaterDescriptorDto, UnitDoctrineMeta},
    wargame_engine::{recompute_sensor_fow_tracks_at_substep, record_engagements},
    wargame_types::TheaterRuntimeState,
    PerceptualTrackInput,
};
use data_ingest::FrozenForceSnapshot;
use indexmap::IndexMap;
use polemos_schemas::{
    CoalitionSideSpec, DeterrencePostureKind, ServiceBranchKind, TheaterEngagementPosture,
};
use sim_analytics::{
    BranchForceProfile, CountryForceContribution, OperationalCampaignConfig, SideAnalyticalInputs,
};
use sim_core::DeterministicWorldEcs;
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use sim_invariants::AllocatedFrontForce;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct StepExecutionParams {
    pub dt_s: f64,
    pub steps: u32,
    pub ai_opponent: bool,
    pub auto_adaptive: bool,
    pub ai_factions: Vec<u16>,
}

#[derive(Debug, Clone, Copy)]
pub struct StepExecutionOutcome {
    pub effective_dt_s: f64,
    pub engagements_recorded: usize,
}

pub fn opposing_anchor(meta: &TheaterRuntimeState, faction_id: u16) -> Wgs84Coord {
    let opp = if faction_id == 1 { 2 } else { 1 };
    if let Some(b) = meta.descriptor.bases.iter().find(|b| b.faction_id == opp) {
        if let Ok(c) = Wgs84Coord::new(b.lat_deg, b.lon_deg, 0.0) {
            return c;
        }
    }
    Wgs84Coord::new(meta.descriptor.center_lat, meta.descriptor.center_lon, 0.0).unwrap_or(
        Wgs84Coord {
            lat_deg: 0.0,
            lon_deg: 0.0,
            alt_m: 0.0,
        },
    )
}

pub fn compute_mean_dist_to_obj_km(
    world: &DeterministicWorldEcs,
    faction_id: u16,
    obj: Wgs84Coord,
) -> Option<f64> {
    let solver = Wgs84GeodesicSolver;
    let mut sum_km = 0.0_f64;
    let mut weight = 0.0_f64;
    for (_, u) in world.iter_units() {
        if u.is_disaggregated_container() || u.faction_id() != faction_id || u.hull_count() == 0 {
            continue;
        }
        if u.position().alt_m > 500.0 {
            continue;
        }
        let w = f64::from(u.hull_count().max(1));
        sum_km += (solver.inverse_geodesic_distance_m(u.position(), obj) / 1_000.0) * w;
        weight += w;
    }
    (weight > 0.0).then_some(sum_km / weight)
}

pub fn ensure_initial_flot_recorded(world: &DeterministicWorldEcs, meta: &mut TheaterRuntimeState) {
    if meta.initial_dist_to_obj_km_a.is_none() {
        meta.initial_dist_to_obj_km_a =
            compute_mean_dist_to_obj_km(world, 1, opposing_anchor(meta, 1));
    }
    if meta.initial_dist_to_obj_km_b.is_none() {
        meta.initial_dist_to_obj_km_b =
            compute_mean_dist_to_obj_km(world, 2, opposing_anchor(meta, 2));
    }
}

pub fn build_both_analytical_sides(
    snap: &FrozenForceSnapshot,
    sides: &[CoalitionSideSpec],
    allocs: &[AllocatedFrontForce],
    lsg_by_iso3: &BTreeMap<String, f64>,
    rflex: &RflexModifierState,
    umbrella: bool,
    diags: &[SidePostureDiagnosticDto],
) -> (SideAnalyticalInputs, SideAnalyticalInputs) {
    let build = |idx: usize, opp: usize, is_a: bool| {
        build_side_analytical_inputs(
            &sides[idx],
            is_a,
            &SideAnalyticalBuildCtx {
                snap,
                allocs,
                lsg_by_iso3,
                rflex,
                enable_extended_umbrella: umbrella,
                opposing_members: &sides[opp].members,
            },
            diags[idx].breakpoint_multiplier,
            diags[idx].homeland_deterrence_active,
        )
    };
    (build(0, 1, true), build(1, 0, false))
}

pub fn build_operational_campaign_config(
    sides: &[CoalitionSideSpec],
    allocs: &[AllocatedFrontForce],
    lsg_by_iso3: &BTreeMap<String, f64>,
    horizon_hours: f64,
    theater_id: &str,
) -> OperationalCampaignConfig {
    let is_maritime_theater = [
        "strait",
        "sea",
        "gulf",
        "med",
        "arctic",
        "oceania",
        "caribbean",
    ]
    .iter()
    .any(|k| theater_id.contains(k));
    let build_side = |side_idx: usize| -> (BranchForceProfile, Vec<CountryForceContribution>) {
        let side = &sides[side_idx];
        let mut prof = BranchForceProfile::default();
        let mut by_iso: BTreeMap<String, ([u32; 4], [f64; 4])> = BTreeMap::new();
        for al in allocs
            .iter()
            .filter(|a| a.faction_id == side.faction_id && a.allocated_units > 0)
        {
            let bi = match al.equipment_class.service_branch() {
                ServiceBranchKind::GroundForces => 0,
                ServiceBranchKind::AirForce => 1,
                ServiceBranchKind::NavalForces => 2,
                ServiceBranchKind::JointEnablers => 3,
            };
            let w = crate::coalition_aar::class_combat_weight(al.equipment_class);
            let lsg = lsg_by_iso3.get(&al.iso3).copied().unwrap_or(0.85);
            let p = f64::from(al.allocated_units) * w * lsg;
            prof.hulls_by_branch[bi] = prof.hulls_by_branch[bi].saturating_add(al.allocated_units);
            prof.power_by_branch[bi] += p;
            let entry = by_iso.entry(al.iso3.clone()).or_insert(([0; 4], [0.0; 4]));
            entry.0[bi] = entry.0[bi].saturating_add(al.allocated_units);
            entry.1[bi] += p;
        }
        let countries = by_iso
            .into_iter()
            .map(|(iso3, (h, p))| CountryForceContribution {
                lsg: lsg_by_iso3.get(&iso3).copied().unwrap_or(0.85),
                iso3,
                side_index: side_idx as u8,
                hulls_by_branch: h,
                power_by_branch: p,
            })
            .collect();
        (prof, countries)
    };
    let (side_a_branches, side_a_countries) = build_side(0);
    let (side_b_branches, side_b_countries) = build_side(1);
    OperationalCampaignConfig {
        horizon_hours: horizon_hours.clamp(2.0, 720.0),
        is_maritime_theater,
        side_a_branches,
        side_b_branches,
        side_a_countries,
        side_b_countries,
    }
}

pub fn init_coalition_runtime_meta(
    world: &DeterministicWorldEcs,
    desc: TheaterDescriptorDto,
    unit_meta: IndexMap<u64, UnitDoctrineMeta>,
    posture: TheaterEngagementPosture,
    side_a_in: &SideAnalyticalInputs,
    side_b_in: &SideAnalyticalInputs,
) -> TheaterRuntimeState {
    let mut meta = TheaterRuntimeState::from_joint(desc, unit_meta);
    meta.posture = posture;
    meta.side_a_nuclear_backed =
        side_a_in.deterrence_posture != DeterrencePostureKind::ConventionalOnly;
    meta.side_b_nuclear_backed =
        side_b_in.deterrence_posture != DeterrencePostureKind::ConventionalOnly;
    meta.side_a_existential_threshold = side_a_in.existential_threat_threshold.mode;
    meta.side_b_existential_threshold = side_b_in.existential_threat_threshold.mode;
    meta.side_a_breakpoint = side_a_in.will_to_fight_breakpoint.mode;
    meta.side_b_breakpoint = side_b_in.will_to_fight_breakpoint.mode;
    let (pa, pb) = (
        side_a_in.committed_combat_power.mode,
        side_b_in.committed_combat_power.mode,
    );
    meta.side_a_is_defending = pb >= pa * 1.8;
    meta.side_b_is_defending = pa >= pb * 1.8;
    ensure_initial_flot_recorded(world, &mut meta);
    meta
}

pub fn execute_campaign_steps(
    world: &mut DeterministicWorldEcs,
    tracks: &mut Vec<PerceptualTrackInput>,
    meta: &mut TheaterRuntimeState,
    params: &StepExecutionParams,
) -> StepExecutionOutcome {
    ensure_initial_flot_recorded(world, meta);
    let steps = params.steps.clamp(1, 2_000);
    let mut last_dt = 30.0_f64;
    let mut total_eng = 0_usize;

    for _ in 0..steps {
        let eff_dt = if params.auto_adaptive {
            world.recommend_adaptive_dt_s()
        } else if params.dt_s.is_finite() {
            params.dt_s.clamp(1.0, 3_600.0)
        } else {
            30.0
        };
        last_dt = eff_dt;
        meta.last_step_dt_s = eff_dt;

        if params.ai_opponent && !params.ai_factions.is_empty() {
            let (meta_snap, facs) = (meta.clone(), params.ai_factions.clone());
            let (mut doc_a, mut doc_b) = (None, None);
            let mut task_updates: Vec<(u64, &'static str)> = Vec::new();
            world.step_tick_with_substep_hook(eff_dt, |w, sub_idx, _sub_dt| {
                let sub_tracks =
                    recompute_sensor_fow_tracks_at_substep(w, &meta_snap, sub_idx as u64);
                let issued = w
                    .tick_index()
                    .wrapping_mul(1_000)
                    .wrapping_add(sub_idx as u64);
                let mut batches = Vec::new();
                for &fac in &facs {
                    let (doc, phase, mut labels, mut b) =
                        plan_single_faction_c2(w, &meta_snap, &sub_tracks, fac, issued);
                    if fac == 1 {
                        doc_a = Some((doc, phase));
                    } else if fac == 2 {
                        doc_b = Some((doc, phase));
                    }
                    task_updates.append(&mut labels);
                    batches.append(&mut b);
                }
                batches
            });
            for (uid, label) in task_updates {
                meta.unit_tactical_tasks.insert(uid, label.to_string());
            }
            if let Some((d, p)) = doc_a {
                (meta.side_a_doctrine, meta.side_a_phase) = (d, p);
            }
            if let Some((d, p)) = doc_b {
                (meta.side_b_doctrine, meta.side_b_phase) = (d, p);
            }
        } else {
            world.step_tick_with_dt(eff_dt);
        }

        let drained = world.drain_engagement_telemetry();
        total_eng += drained.len();
        record_engagements(world, meta, drained);
        if meta.dynamic_sensors_enabled {
            *tracks = recompute_sensor_fow_tracks_at_substep(world, meta, 0);
        }
    }
    StepExecutionOutcome {
        effective_dt_s: last_dt,
        engagements_recorded: total_eng,
    }
}
