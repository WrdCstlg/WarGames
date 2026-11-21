//! Deterministic Live Campaign Outcome Mapper (`D-019` / `D-034` / `D-035` / `SL-13`).
//! Maps live `DeterministicWorldEcs` state to cumulative branch/side hull attrition, readiness,
//! munition ratios, WGS-84 FLOT progress, operational doctrine, and war-termination regimes.

pub use crate::campaign_stepper::{compute_mean_dist_to_obj_km, opposing_anchor};
use crate::{wargame_types::TheaterRuntimeState, SessionRole};
use polemos_schemas::ServiceBranchKind;
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, UnitEcsComponent};

const BRANCH_NAMES: [&str; 4] = ["GroundForces", "AirForce", "NavalForces", "JointEnablers"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimulatedOutcomeRegime {
    InProgress,
    SideAConventionalAdvantage,
    SideBConventionalAdvantage,
    OperationalStalemate,
    DefenseInDepthHold,
    ExistentialDeterrenceStandoff,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchHullSummaryDto {
    pub branch: String,
    pub initial_hulls: u32,
    pub surviving_hulls: u32,
    pub lost_hulls: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SideLiveSummaryDto {
    pub faction_id: u16,
    pub initial_hulls: u32,
    pub surviving_hulls: u32,
    pub lost_hulls: u32,
    pub loss_ratio: f64,
    pub mean_readiness_pct: f64,
    pub munition_remaining_ratio: f64,
    pub flot_progress_km: f64,
    pub active_doctrine: String,
    pub campaign_phase: String,
    pub nuclear_backed: bool,
    pub existential_threshold: f64,
    pub branches: Vec<BranchHullSummaryDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveOutcomeSummaryDto {
    pub sim_elapsed_seconds: f64,
    pub side_a: SideLiveSummaryDto,
    pub side_b: SideLiveSummaryDto,
    pub escalation_shadow_index: f64,
    pub existential_standoff_triggered: bool,
    pub simulated_outcome_regime: SimulatedOutcomeRegime,
}

fn canonical_branch_idx(u: &UnitEcsComponent, meta: &TheaterRuntimeState) -> usize {
    if let Some(eq) = u.equipment_class() {
        return match eq.service_branch() {
            ServiceBranchKind::GroundForces => 0,
            ServiceBranchKind::AirForce => 1,
            ServiceBranchKind::NavalForces => 2,
            ServiceBranchKind::JointEnablers => 3,
        };
    }
    match meta
        .unit_meta
        .get(&u.entity_id())
        .map(|m| m.branch.as_str())
    {
        Some("AirForce") => 1,
        Some("Navy" | "Subsurface") => 2,
        Some("AirDefense" | "Logistics") => 3,
        _ => 0,
    }
}

fn side_meta_tuple(meta: &TheaterRuntimeState, fac: u16) -> (Option<f64>, &str, &str, bool, f64) {
    if fac == 1 {
        (
            meta.initial_dist_to_obj_km_a,
            &meta.side_a_doctrine,
            &meta.side_a_phase,
            meta.side_a_nuclear_backed,
            meta.side_a_existential_threshold,
        )
    } else {
        (
            meta.initial_dist_to_obj_km_b,
            &meta.side_b_doctrine,
            &meta.side_b_phase,
            meta.side_b_nuclear_backed,
            meta.side_b_existential_threshold,
        )
    }
}

fn build_truth_side(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
    faction_id: u16,
) -> SideLiveSummaryDto {
    let (mut init_total, mut surv_total, mut rd_n) = (0_u32, 0_u32, 0_u32);
    let (mut mun_init, mut mun_cur) = (0_u64, 0_u64);
    let mut rd_sum = 0.0_f64;
    let mut br_counts = [(0_u32, 0_u32); 4];

    for (_, u) in world.iter_units() {
        if u.is_disaggregated_container() || u.faction_id() != faction_id {
            continue;
        }
        let init_h = meta
            .unit_meta
            .get(&u.entity_id())
            .map_or(u.initial_hulls(), |m| m.initial_hulls);
        let cur_h = u.hull_count();
        init_total = init_total.saturating_add(init_h);
        surv_total = surv_total.saturating_add(cur_h);
        mun_init =
            mun_init.saturating_add(u64::from(u.initial_munitions().max(u.munition_rounds())));
        mun_cur = mun_cur.saturating_add(u64::from(u.munition_rounds()));
        if cur_h > 0 {
            rd_sum += f64::from(u.readiness_pct());
            rd_n += 1;
        }
        let slot = &mut br_counts[canonical_branch_idx(u, meta)];
        *slot = (slot.0.saturating_add(init_h), slot.1.saturating_add(cur_h));
    }
    let lost_total = init_total.saturating_sub(surv_total);
    let loss_ratio = if init_total > 0 {
        f64::from(lost_total) / f64::from(init_total)
    } else {
        0.0
    };
    let (init_d, doc, phase, nuc, thr) = side_meta_tuple(meta, faction_id);
    let cur_d = compute_mean_dist_to_obj_km(world, faction_id, opposing_anchor(meta, faction_id));
    let branches = BRANCH_NAMES
        .into_iter()
        .enumerate()
        .map(|(i, b)| BranchHullSummaryDto {
            branch: b.to_string(),
            initial_hulls: br_counts[i].0,
            surviving_hulls: br_counts[i].1,
            lost_hulls: br_counts[i].0.saturating_sub(br_counts[i].1),
        })
        .collect();
    SideLiveSummaryDto {
        faction_id,
        initial_hulls: init_total,
        surviving_hulls: surv_total,
        lost_hulls: lost_total,
        loss_ratio,
        mean_readiness_pct: if rd_n > 0 {
            rd_sum / f64::from(rd_n)
        } else {
            0.0
        },
        munition_remaining_ratio: if mun_init > 0 {
            (mun_cur as f64 / mun_init as f64).clamp(0.0, 1.0)
        } else {
            1.0
        },
        flot_progress_km: init_d.zip(cur_d).map_or(0.0, |(d0, d1)| d0 - d1),
        active_doctrine: doc.to_string(),
        campaign_phase: phase.to_string(),
        nuclear_backed: nuc,
        existential_threshold: thr,
        branches,
    }
}

fn redact_enemy_for_fow(s: &mut SideLiveSummaryDto, confirmed_kills: u32) {
    (s.initial_hulls, s.surviving_hulls, s.lost_hulls) = (0, 0, confirmed_kills);
    s.loss_ratio = 0.0;
    s.mean_readiness_pct = 0.0;
    s.munition_remaining_ratio = 0.0;
    s.flot_progress_km = 0.0;
    s.active_doctrine = "SENSOR_FOW_REDACTED".to_string();
    s.campaign_phase = "SENSOR_FOW_REDACTED".to_string();
    s.nuclear_backed = false;
    s.existential_threshold = 0.0;
    s.branches.clear();
}

pub fn compute_live_outcome_summary(
    world: &DeterministicWorldEcs,
    meta: &TheaterRuntimeState,
    role: SessionRole,
) -> LiveOutcomeSummaryDto {
    let (mut side_a, mut side_b) = (
        build_truth_side(world, meta, 1),
        build_truth_side(world, meta, 2),
    );
    let shadow_of = |s: &SideLiveSummaryDto| {
        if s.nuclear_backed {
            (s.loss_ratio / s.existential_threshold.max(0.05)).clamp(0.0, 1.5)
        } else {
            0.0
        }
    };
    let (sh_a, sh_b) = (shadow_of(&side_a), shadow_of(&side_b));
    let standoff_a = side_a.nuclear_backed && side_a.loss_ratio >= side_a.existential_threshold;
    let standoff_b = side_b.nuclear_backed && side_b.loss_ratio >= side_b.existential_threshold;
    let mut standoff = standoff_a || standoff_b;
    let (t, la, lb) = (
        world.sim_elapsed_seconds(),
        side_a.loss_ratio,
        side_b.loss_ratio,
    );
    let hold_a = side_a.active_doctrine == "DefenseInDepthDenial"
        && la < meta.side_a_breakpoint
        && side_b.flot_progress_km < 35.0;
    let hold_b = side_b.active_doctrine == "DefenseInDepthDenial"
        && lb < meta.side_b_breakpoint
        && side_a.flot_progress_km < 35.0;
    let mut regime = if standoff {
        SimulatedOutcomeRegime::ExistentialDeterrenceStandoff
    } else if world.tick_index() == 0 || (t < 900.0 && la < 0.08 && lb < 0.08) {
        SimulatedOutcomeRegime::InProgress
    } else if t >= 3_600.0 && (hold_a || hold_b) {
        SimulatedOutcomeRegime::DefenseInDepthHold
    } else if (lb >= meta.side_b_breakpoint && la < meta.side_a_breakpoint)
        || (t >= 1_800.0 && lb >= 0.08 && lb >= la * 1.35)
    {
        SimulatedOutcomeRegime::SideAConventionalAdvantage
    } else if (la >= meta.side_a_breakpoint && lb < meta.side_b_breakpoint)
        || (t >= 1_800.0 && la >= 0.08 && la >= lb * 1.35)
    {
        SimulatedOutcomeRegime::SideBConventionalAdvantage
    } else if t >= 3_600.0 && (la >= 0.04 || lb >= 0.04) {
        SimulatedOutcomeRegime::OperationalStalemate
    } else {
        SimulatedOutcomeRegime::InProgress
    };
    let mut shadow = sh_a.max(sh_b).min(1.0);

    if !role.is_white_cell() {
        let v = role.viewer_faction_id();
        if v != 1 {
            redact_enemy_for_fow(
                &mut side_a,
                if v == 2 {
                    meta.cumulative_kills(2, 1)
                } else {
                    0
                },
            );
        }
        if v != 2 {
            redact_enemy_for_fow(
                &mut side_b,
                if v == 1 {
                    meta.cumulative_kills(1, 2)
                } else {
                    0
                },
            );
        }
        shadow = match v {
            1 => sh_a.min(1.0),
            2 => sh_b.min(1.0),
            _ => 0.0,
        };
        standoff = match v {
            1 => standoff_a,
            2 => standoff_b,
            _ => false,
        };
        regime = if standoff {
            SimulatedOutcomeRegime::ExistentialDeterrenceStandoff
        } else {
            SimulatedOutcomeRegime::InProgress
        };
    }

    LiveOutcomeSummaryDto {
        sim_elapsed_seconds: t,
        side_a,
        side_b,
        escalation_shadow_index: shadow,
        existential_standoff_triggered: standoff,
        simulated_outcome_regime: regime,
    }
}
