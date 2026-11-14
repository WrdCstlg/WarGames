//! Coherent Multi-Axis Scenario Auto-Select Solver (`D-031` / `GW-T18`).

use crate::security_competition::{
    resolve_dyad_security_competition_and_posture, ResolvedTheaterPostureResp,
};
use data_ingest::FrozenForceSnapshot;
use polemos_schemas::{
    AggregateEquipmentClass, DeterrencePostureKind, ServiceBranchKind, SessionPurposeKind,
    TheaterEngagementPosture,
};
use serde::{Deserialize, Serialize};
use sim_geodesy::{Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::BTreeMap;

#[path = "coherent_force_doctrine.rs"]
mod coherent_force_doctrine;
use coherent_force_doctrine::{classify_archetype, solve_side_shares};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoherentAutoPlanReq {
    #[serde(default)]
    pub as_of_year: Option<u16>,
    pub focus_iso3: String,
    pub auto_belligerents: bool,
    #[serde(default)]
    pub current_side_a: Vec<String>,
    #[serde(default)]
    pub current_side_b: Vec<String>,
    #[serde(default)]
    pub current_neutrals: Vec<String>,
    pub auto_theater: bool,
    #[serde(default)]
    pub current_theater_ref: String,
    #[serde(default)]
    pub auto_force_branches: Vec<ServiceBranchKind>,
    pub auto_run_params: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoherentAutoPlanResp {
    pub as_of_year: u16,
    pub focus_iso3: String,
    pub side_a_iso3: Vec<String>,
    pub side_b_iso3: Vec<String>,
    pub neutrals_iso3: Vec<String>,
    pub theater_ref: String,
    pub resolved_posture: ResolvedTheaterPostureResp,
    pub theater_domain_archetype: String,
    pub side_a_class_shares: BTreeMap<AggregateEquipmentClass, f64>,
    pub side_b_class_shares: BTreeMap<AggregateEquipmentClass, f64>,
    pub side_a_branch_shares: BTreeMap<ServiceBranchKind, f64>,
    pub side_b_branch_shares: BTreeMap<ServiceBranchKind, f64>,
    pub enable_extended_umbrella: bool,
    pub campaign_horizon_ticks: u16,
    pub mc_runs: u32,
    pub master_seed: u64,
    pub session_purpose: SessionPurposeKind,
    pub rationale_bullets: Vec<String>,
}

fn are_defense_allies(snap: &FrozenForceSnapshot, iso_a: &str, iso_b: &str) -> bool {
    if snap.alliance_hints.iter().any(|h| {
        h.defense_pact
            && ((h.iso3_a == iso_a && h.iso3_b == iso_b)
                || (h.iso3_a == iso_b && h.iso3_b == iso_a))
    }) {
        return true;
    }
    let ga = snap
        .countries
        .get(iso_a)
        .and_then(|c| c.deterrence_posture.umbrella_guarantor_iso3.as_deref());
    let gb = snap
        .countries
        .get(iso_b)
        .and_then(|c| c.deterrence_posture.umbrella_guarantor_iso3.as_deref());
    ga.is_some() && ga == gb || ga == Some(iso_b) || gb == Some(iso_a)
}

fn solve_belligerents(
    snap: &FrozenForceSnapshot,
    focus: &str,
) -> (Vec<String>, Vec<String>, Vec<String>, String) {
    if let Some(fp) = snap
        .flashpoint_dyads
        .iter()
        .find(|d| d.side_a_hint.first().is_some_and(|s| s == focus))
    {
        return (
            fp.side_a_hint.clone(),
            fp.side_b_hint.clone(),
            fp.neutral_hint.clone(),
            format!(
                "Belligerents auto-selected from `{}` led by {focus}.",
                fp.dyad_id
            ),
        );
    }
    if let Some(fp) = snap
        .flashpoint_dyads
        .iter()
        .find(|d| d.side_b_hint.first().is_some_and(|s| s == focus))
    {
        return (
            fp.side_b_hint.clone(),
            fp.side_a_hint.clone(),
            fp.neutral_hint.clone(),
            format!(
                "Belligerents auto-selected from `{}` with {focus} as Side A.",
                fp.dyad_id
            ),
        );
    }
    if let Some(fp) = snap.flashpoint_dyads.iter().find(|d| {
        d.side_a_hint.iter().any(|s| s == focus) || d.side_b_hint.iter().any(|s| s == focus)
    }) {
        let in_a = fp.side_a_hint.iter().any(|s| s == focus);
        let (mut sa, sb) = if in_a {
            (fp.side_a_hint.clone(), fp.side_b_hint.clone())
        } else {
            (fp.side_b_hint.clone(), fp.side_a_hint.clone())
        };
        sa.retain(|x| x != focus);
        sa.insert(0, focus.to_string());
        return (
            sa,
            sb,
            fp.neutral_hint.clone(),
            format!(
                "Belligerents aligned to `{}` centered on {focus}.",
                fp.dyad_id
            ),
        );
    }

    let f_cp = snap.countries.get(focus).expect("verified focus");
    let f_coord = Wgs84Coord::new(f_cp.capital_lat_deg, f_cp.capital_lon_deg, 0.0).expect("coord");
    let f_mil = f_cp.military_capability.active_personnel.value.max(1.0);
    let solver = Wgs84GeodesicSolver;
    let mut ranked: Vec<(f64, String)> = snap
        .countries
        .values()
        .filter(|c| c.iso3 != focus)
        .filter_map(|c| {
            let cc = Wgs84Coord::new(c.capital_lat_deg, c.capital_lon_deg, 0.0).ok()?;
            let dk = solver.inverse_geodesic(f_coord, cc).distance_m / 1_000.0;
            let c_mil = c.military_capability.active_personnel.value.max(1.0);
            let parity = 1.0 / (1.0 + (f_mil / c_mil).ln().abs());
            let non_ally = !are_defense_allies(snap, focus, &c.iso3);
            let score = (if non_ally { 2.0 } else { 0.3 }) * parity * (3_500.0 / (dk + 350.0));
            Some((score, c.iso3.clone()))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let rival = ranked
        .first()
        .map_or_else(|| "RUS".to_string(), |r| r.1.clone());
    let mut side_a = vec![focus.to_string()];
    for c in snap.countries.values() {
        if side_a.len() >= 2 {
            break;
        }
        if c.iso3 != focus && c.iso3 != rival && are_defense_allies(snap, focus, &c.iso3) {
            if let Ok(cc) = Wgs84Coord::new(c.capital_lat_deg, c.capital_lon_deg, 0.0) {
                if solver.inverse_geodesic(f_coord, cc).distance_m / 1_000.0 <= 3_400.0 {
                    side_a.push(c.iso3.clone());
                }
            }
        }
    }
    let neutral = ranked
        .iter()
        .map(|(_, iso)| iso)
        .find(|iso| *iso != &rival && !side_a.contains(iso))
        .cloned()
        .into_iter()
        .collect();
    (
        side_a,
        vec![rival.clone()],
        neutral,
        format!(
            "Derived regional peer dyad ({focus} vs {rival}) via WGS-84 proximity & force parity."
        ),
    )
}

/// Computes a coherent multi-axis scenario configuration across belligerents, theater, 4 branches, and sweep parameters.
pub fn solve_coherent_auto_plan(
    snap: &FrozenForceSnapshot,
    req: &CoherentAutoPlanReq,
) -> Result<CoherentAutoPlanResp, (String, String)> {
    let focus = if req.focus_iso3.trim().is_empty() {
        "USA".to_string()
    } else {
        req.focus_iso3.trim().to_ascii_uppercase()
    };
    if !snap.countries.contains_key(&focus) {
        return Err((
            "UNKNOWN_COUNTRY".to_string(),
            format!("Unknown ISO3 `{focus}`"),
        ));
    }
    let mut notes = Vec::new();
    let (side_a, side_b, neutrals) = if req.auto_belligerents
        || req.current_side_a.is_empty()
        || req.current_side_b.is_empty()
    {
        let (sa, sb, nn, note) = solve_belligerents(snap, &focus);
        notes.push(note);
        (sa, sb, nn)
    } else {
        (
            req.current_side_a.clone(),
            req.current_side_b.clone(),
            req.current_neutrals.clone(),
        )
    };

    let requested_th = if req.auto_theater || req.current_theater_ref.trim().is_empty() {
        "auto_security_competition".to_string()
    } else {
        req.current_theater_ref.trim().to_string()
    };
    let resolved =
        resolve_dyad_security_competition_and_posture(snap, &side_a, &side_b, &requested_th)?;
    notes.push(resolved.rationale.clone());
    let arch = classify_archetype(&resolved.resolved_theater.id);
    let (sa_cls, sa_br) =
        solve_side_shares(snap, &side_a, 1, &resolved.members, resolved.posture, arch);
    let (sb_cls, sb_br) =
        solve_side_shares(snap, &side_b, 2, &resolved.members, resolved.posture, arch);
    let br_scope = if req.auto_force_branches.is_empty() || req.auto_force_branches.len() == 4 {
        "all 4 branches".to_string()
    } else {
        format!("{:?}", req.auto_force_branches)
    };
    notes.push(format!(
        "Force doctrine ({br_scope}) calibrated to `{arch}` geometry and `{:?}` lift envelope.",
        resolved.posture
    ));

    let all_isos: Vec<&String> = side_a.iter().chain(side_b.iter()).collect();
    let umbrella = all_isos.iter().any(|iso| {
        snap.countries.get(*iso).is_some_and(|c| {
            c.deterrence_posture.posture == DeterrencePostureKind::ExtendedUmbrella
        })
    });
    let has_det = all_isos.iter().any(|iso| {
        snap.countries.get(*iso).is_some_and(|c| {
            c.deterrence_posture.posture != DeterrencePostureKind::ConventionalOnly
        })
    });
    let horizon = match (resolved.posture, arch) {
        (TheaterEngagementPosture::PeripheryExpeditionary, _) => 14,
        (_, "MARITIME_ARCHIPELAGIC") => 10,
        _ => 12,
    };
    let mc_runs = if has_det { 140 } else { 96 };
    let mut hash = 14_695_981_039_346_656_037_u64;
    let seed_key = format!(
        "{}:{:?}:{:?}:{}",
        snap.as_of_year, side_a, side_b, resolved.resolved_theater.id
    );
    for b in seed_key.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    let master_seed = (hash % 899_999_999) + 100_000_000;

    Ok(CoherentAutoPlanResp {
        as_of_year: snap.as_of_year,
        focus_iso3: focus,
        side_a_iso3: side_a,
        side_b_iso3: side_b,
        neutrals_iso3: neutrals,
        theater_ref: requested_th,
        resolved_posture: resolved,
        theater_domain_archetype: arch.to_string(),
        side_a_class_shares: sa_cls,
        side_b_class_shares: sb_cls,
        side_a_branch_shares: sa_br,
        side_b_branch_shares: sb_br,
        enable_extended_umbrella: umbrella,
        campaign_horizon_ticks: horizon,
        mc_runs,
        master_seed,
        session_purpose: SessionPurposeKind::SystemExploration,
        rationale_bullets: notes,
    })
}
