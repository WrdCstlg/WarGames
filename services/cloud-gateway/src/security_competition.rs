//! Core Security Competition vs Periphery Expeditionary Theater Mechanics (`D-029` / `GW-T15`).

use crate::{
    dyad_theater_gen::generate_dyad_theater_from_snapshot,
    theater_catalog::{list_global_theaters, TheaterDescriptorDto},
};
use data_ingest::{FlashpointDyadHint, FrozenForceSnapshot};
use polemos_schemas::TheaterEngagementPosture;
use serde::{Deserialize, Serialize};
use sim_analytics::compute_boulding_lsg_multiplier;
use sim_geodesy::{Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::{BTreeMap, BTreeSet};

#[path = "periphery_lift_caps.rs"]
mod periphery_lift_caps;
pub use periphery_lift_caps::apply_periphery_expeditionary_posture;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveTheaterPostureReq {
    #[serde(default)]
    pub as_of_year: Option<u16>,
    pub side_a_iso3: Vec<String>,
    pub side_b_iso3: Vec<String>,
    #[serde(default)]
    pub requested_theater_ref: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberTheaterRoleDto {
    pub iso3: String,
    pub faction_id: u16,
    pub distance_to_theater_km: f64,
    pub is_local_homeland: bool,
    pub boulding_lsg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SidePostureDiagnosticDto {
    pub faction_id: u16,
    pub side_id: String,
    pub has_local_homeland_member: bool,
    pub pre_cap_heavy_ground_units: u32,
    pub post_cap_heavy_ground_units: u32,
    pub expeditionary_lift_capacity: u32,
    pub breakpoint_multiplier: f64,
    pub homeland_deterrence_active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedTheaterPostureResp {
    pub requested_theater_ref: String,
    pub resolved_theater: TheaterDescriptorDto,
    pub primary_security_competition_theater_id: String,
    pub primary_security_competition_theater_name: String,
    pub posture: TheaterEngagementPosture,
    pub rationale: String,
    pub members: Vec<MemberTheaterRoleDto>,
    pub boulding_lsg_by_iso3: BTreeMap<String, f64>,
}

fn is_sovereign_border_theater(iso: &str, tid: &str) -> bool {
    match iso {
        "USA" => tid == "caribbean_panama" || tid == "arctic_giuk",
        "CAN" => tid == "arctic_giuk",
        "RUS" => "suwalki_baltic,black_sea_pontic,arctic_giuk,south_caucasus,central_asia,korean_peninsula".split(',').any(|x| x == tid),
        "CHN" => "taiwan_strait,south_china_sea,east_china_sea,korean_peninsula,himalayan_lac,southeast_asia_mekong,central_asia".split(',').any(|x| x == tid),
        "IND" => tid == "south_asia_punjab" || tid == "himalayan_lac",
        "AUS" | "NZL" | "PNG" => tid == "oceania_coral_sea",
        "BRA" => tid == "northern_andes_essequibo",
        _ => false,
    }
}

fn is_member_local_homeland(iso: &str, tid: &str, dk: f64, snap: &FrozenForceSnapshot) -> bool {
    dk <= 2_100.0
        || is_sovereign_border_theater(iso, tid)
        || snap.flashpoint_dyads.iter().any(|d| {
            d.theater_ref == tid
                && dk <= 3_800.0
                && (d.side_a_hint.first().is_some_and(|s| s == iso)
                    || d.side_b_hint.first().is_some_and(|s| s == iso))
        })
}

fn dir_score(
    sx: &BTreeSet<String>,
    sy: &BTreeSet<String>,
    lx: &str,
    ly: &str,
    d: &FlashpointDyadHint,
) -> i32 {
    let hx = d.side_a_hint.iter().filter(|x| sx.contains(*x)).count() as i32;
    let hy = d.side_b_hint.iter().filter(|x| sy.contains(*x)).count() as i32;
    if hx == 0 || hy == 0 {
        return 0;
    }
    hx * 3
        + hy * 3
        + if d.side_a_hint.first().is_some_and(|x| x == lx) {
            8
        } else {
            0
        }
        + if d.side_b_hint.first().is_some_and(|x| x == ly) {
            8
        } else {
            0
        }
}

fn detect_primary_theater(
    snap: &FrozenForceSnapshot,
    side_a: &[String],
    side_b: &[String],
) -> Result<TheaterDescriptorDto, (String, String)> {
    let all_global = list_global_theaters();
    let set_a: BTreeSet<String> = side_a.iter().map(|s| s.to_ascii_uppercase()).collect();
    let set_b: BTreeSet<String> = side_b.iter().map(|s| s.to_ascii_uppercase()).collect();
    let la = side_a
        .first()
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();
    let lb = side_b
        .first()
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();

    let best_hint = snap
        .flashpoint_dyads
        .iter()
        .map(|d| {
            let s =
                dir_score(&set_a, &set_b, &la, &lb, d).max(dir_score(&set_b, &set_a, &lb, &la, d));
            (s, d.theater_ref.as_str())
        })
        .filter(|(s, _)| *s >= 14)
        .max_by_key(|(s, _)| *s);
    if let Some((_, tid)) = best_hint {
        if let Some(found) = all_global.iter().find(|t| t.id == tid) {
            return Ok(found.clone());
        }
    }

    let dyad = generate_dyad_theater_from_snapshot(snap, side_a, side_b)?;
    let mid = Wgs84Coord::new(dyad.theater.center_lat, dyad.theater.center_lon, 0.0).expect("mid");
    let solver = Wgs84GeodesicSolver;
    let closest = all_global
        .into_iter()
        .filter_map(|th| {
            let tc = Wgs84Coord::new(th.center_lat, th.center_lon, 0.0).ok()?;
            let dk = solver.inverse_geodesic(mid, tc).distance_m / 1_000.0;
            (dk <= 1_150.0).then_some((dk, th))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    Ok(closest.map_or(dyad.theater, |(_, th)| th))
}

/// Resolves the active operational theater, primary security-competition theater, and posture (`D-029`).
pub fn resolve_dyad_security_competition_and_posture(
    snap: &FrozenForceSnapshot,
    side_a_iso3: &[String],
    side_b_iso3: &[String],
    requested_theater_ref: &str,
) -> Result<ResolvedTheaterPostureResp, (String, String)> {
    let primary = detect_primary_theater(snap, side_a_iso3, side_b_iso3)?;
    let req_trim = requested_theater_ref.trim();
    let resolved = if req_trim.is_empty() || req_trim == "auto_security_competition" {
        primary.clone()
    } else if req_trim == "auto_dyad" || req_trim.starts_with("dyad:") {
        generate_dyad_theater_from_snapshot(snap, side_a_iso3, side_b_iso3)?.theater
    } else {
        list_global_theaters()
            .into_iter()
            .find(|t| t.id == req_trim)
            .ok_or_else(|| {
                (
                    "UNKNOWN_THEATER".to_string(),
                    format!("Unknown `{req_trim}`"),
                )
            })?
    };

    let solver = Wgs84GeodesicSolver;
    let th_center = Wgs84Coord::new(resolved.center_lat, resolved.center_lon, 0.0).expect("center");
    let mut raw_members: Vec<(String, u16, Wgs84Coord, f64, bool)> = Vec::new();
    for (fac, list) in [(1_u16, side_a_iso3), (2_u16, side_b_iso3)] {
        for raw_iso in list {
            let iso = raw_iso.to_ascii_uppercase();
            let cp = snap
                .countries
                .get(&iso)
                .ok_or_else(|| ("UNKNOWN_COUNTRY".to_string(), format!("Unknown `{iso}`")))?;
            let cap = Wgs84Coord::new(cp.capital_lat_deg, cp.capital_lon_deg, 0.0)
                .map_err(|e| ("GEODESY_ERR".to_string(), e.to_string()))?;
            let dk = solver.inverse_geodesic(cap, th_center).distance_m / 1_000.0;
            raw_members.push((
                iso.clone(),
                fac,
                cap,
                dk,
                is_member_local_homeland(&iso, &resolved.id, dk, snap),
            ));
        }
    }

    let both_local =
        raw_members.iter().any(|m| m.1 == 1 && m.4) && raw_members.iter().any(|m| m.1 == 2 && m.4);
    let is_core = resolved.id == primary.id
        || req_trim.is_empty()
        || req_trim == "auto_security_competition"
        || req_trim == "auto_dyad"
        || req_trim.starts_with("dyad:")
        || both_local;
    let posture = if is_core {
        TheaterEngagementPosture::CoreSecurityCompetition
    } else {
        TheaterEngagementPosture::PeripheryExpeditionary
    };

    let mut members = Vec::with_capacity(raw_members.len());
    let mut lsg_map = BTreeMap::new();
    for (iso, fac, cap, dk, local) in raw_members {
        let alpha = if is_core || local { 0.045 } else { 0.085 };
        let lsg = compute_boulding_lsg_multiplier(cap, th_center, alpha).map_or(0.75, |(_, m)| m);
        lsg_map.insert(iso.clone(), lsg);
        members.push(MemberTheaterRoleDto {
            iso3: iso,
            faction_id: fac,
            distance_to_theater_km: (dk * 10.0).round() / 10.0,
            is_local_homeland: local,
            boulding_lsg: (lsg * 1_000.0).round() / 1_000.0,
        });
    }

    let rationale = if is_core {
        format!(
            "Core Security Competition in {}: direct homeland proximity or primary rivalry corridor. Standard distance decay applies, continental ground forces mobilize in full, and homeland nuclear deterrence thresholds remain active.",
            resolved.name
        )
    } else {
        format!(
            "Periphery / Expeditionary Conflict in {} (outside primary security competition {}): distant heavy ground forces are capped by strategic airlift and sealift, distance decay steepens, expeditionary endurance breakpoints tighten, and homeland deterrence applies only to local states.",
            resolved.name, primary.name
        )
    };

    Ok(ResolvedTheaterPostureResp {
        requested_theater_ref: if req_trim.is_empty() {
            "auto_security_competition".to_string()
        } else {
            req_trim.to_string()
        },
        resolved_theater: resolved,
        primary_security_competition_theater_id: primary.id,
        primary_security_competition_theater_name: primary.name,
        posture,
        rationale,
        members,
        boulding_lsg_by_iso3: lsg_map,
    })
}
