//! Coherent Multi-Axis Scenario Auto-Select Solver (`D-031` / `D-033` / `UX-T03`).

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
use std::collections::{BTreeMap, BTreeSet};

#[path = "coherent_force_doctrine.rs"]
mod coherent_force_doctrine;
use coherent_force_doctrine::{classify_archetype, solve_side_shares};

#[path = "coherent_party_completion.rs"]
mod coherent_party_completion;
use coherent_party_completion::{
    are_defense_allies, canonical_side_seed_key, complete_parties_around_pins, normalize_iso_list,
    rank_peer_rivals,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoherentAutoPlanReq {
    #[serde(default)]
    pub as_of_year: Option<u16>,
    pub focus_iso3: String,
    pub auto_belligerents: bool,
    #[serde(default)]
    pub complete_allies: bool,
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
    let ranked = rank_peer_rivals(snap, focus, &BTreeSet::new());
    let rival = ranked.first().cloned().unwrap_or_else(|| "RUS".to_string());
    let mut side_a = vec![focus.to_string()];
    for c in snap.countries.values() {
        if side_a.len() >= 2 {
            break;
        }
        if c.iso3 != focus && c.iso3 != rival && are_defense_allies(snap, focus, &c.iso3) {
            if let Ok(cc) = Wgs84Coord::new(c.capital_lat_deg, c.capital_lon_deg, 0.0) {
                if Wgs84GeodesicSolver.inverse_geodesic(f_coord, cc).distance_m / 1_000.0 <= 3_400.0
                {
                    side_a.push(c.iso3.clone());
                }
            }
        }
    }
    let neutral = ranked
        .into_iter()
        .find(|iso| iso != &rival && !side_a.contains(iso))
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
    let norm_a = normalize_iso_list(snap, &req.current_side_a)?;
    let norm_b = normalize_iso_list(snap, &req.current_side_b)?;
    let norm_n = normalize_iso_list(snap, &req.current_neutrals)?;

    let mut notes = Vec::new();
    let (side_a, side_b, neutrals) = if req.complete_allies
        && (!norm_a.is_empty() || !norm_b.is_empty())
    {
        let comp = complete_parties_around_pins(snap, &norm_a, &norm_b, &norm_n)?;
        notes.push(comp.rationale);
        (comp.side_a, comp.side_b, comp.neutrals)
    } else if req.auto_belligerents {
        let (sa, sb, nn, note) = solve_belligerents(snap, &focus);
        notes.push(note);
        (sa, sb, nn)
    } else {
        if norm_a.is_empty() || norm_b.is_empty() {
            return Err((
                "ROSTER_INCOMPLETE".to_string(),
                "Both Side A and Side B require at least one country when party auto-select is paused.".to_string(),
            ));
        }
        if norm_a.iter().any(|x| norm_b.contains(x)) {
            return Err((
                "COALITION_OVERLAP".to_string(),
                "Side A and Side B cannot share the same country.".to_string(),
            ));
        }
        let clean_n: Vec<String> = norm_n
            .into_iter()
            .filter(|x| !norm_a.contains(x) && !norm_b.contains(x))
            .collect();
        (norm_a, norm_b, clean_n)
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
        "{}:{}:{}:{}",
        snap.as_of_year,
        canonical_side_seed_key(&side_a),
        canonical_side_seed_key(&side_b),
        resolved.resolved_theater.id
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
