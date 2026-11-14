//! Coalition Party Safeguards, Order-Independent Seed & Ally Completion (`D-033` / `UX-T03`).

use data_ingest::FrozenForceSnapshot;
use polemos_schemas::DeterrencePostureKind;
use sim_geodesy::{Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::BTreeSet;

pub fn are_defense_allies(snap: &FrozenForceSnapshot, iso_a: &str, iso_b: &str) -> bool {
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

pub fn normalize_iso_list(
    snap: &FrozenForceSnapshot,
    raw: &[String],
) -> Result<Vec<String>, (String, String)> {
    let mut out = Vec::with_capacity(raw.len());
    for item in raw {
        let iso = item.trim().to_ascii_uppercase();
        if iso.is_empty() {
            continue;
        }
        if !snap.countries.contains_key(&iso) {
            return Err((
                "UNKNOWN_COUNTRY".to_string(),
                format!("Unknown ISO3 `{iso}`"),
            ));
        }
        if !out.contains(&iso) {
            out.push(iso);
        }
    }
    Ok(out)
}

/// Canonical order-independent side key (`SG-8`): preserves `lead` at index 0 and sorts remaining members.
pub fn canonical_side_seed_key(side: &[String]) -> String {
    let Some((lead, rest)) = side.split_first() else {
        return String::new();
    };
    let mut tail: Vec<&str> = rest.iter().map(String::as_str).collect();
    tail.sort_unstable();
    tail.dedup();
    format!("{lead}+{}", tail.join(","))
}

fn geodesic_km(snap: &FrozenForceSnapshot, iso_a: &str, iso_b: &str) -> Option<f64> {
    let ca = snap.countries.get(iso_a)?;
    let cb = snap.countries.get(iso_b)?;
    let a = Wgs84Coord::new(ca.capital_lat_deg, ca.capital_lon_deg, 0.0).ok()?;
    let b = Wgs84Coord::new(cb.capital_lat_deg, cb.capital_lon_deg, 0.0).ok()?;
    Some(Wgs84GeodesicSolver.inverse_geodesic(a, b).distance_m / 1_000.0)
}

pub fn rank_peer_rivals(
    snap: &FrozenForceSnapshot,
    focus: &str,
    excluded: &BTreeSet<String>,
) -> Vec<String> {
    let Some(f_cp) = snap.countries.get(focus) else {
        return Vec::new();
    };
    let f_mil = f_cp.military_capability.active_personnel.value.max(1.0);
    let mut ranked: Vec<(f64, String)> = snap
        .countries
        .values()
        .filter(|c| c.iso3 != focus && !excluded.contains(&c.iso3))
        .filter_map(|c| {
            let dk = geodesic_km(snap, focus, &c.iso3)?;
            let c_mil = c.military_capability.active_personnel.value.max(1.0);
            let parity = 1.0 / (1.0 + (f_mil / c_mil).ln().abs());
            let non_ally = !are_defense_allies(snap, focus, &c.iso3);
            let score = (if non_ally { 2.0 } else { 0.3 }) * parity * (3_500.0 / (dk + 350.0));
            Some((score, c.iso3.clone()))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().map(|(_, iso)| iso).collect()
}

fn find_rival_for_lead(
    snap: &FrozenForceSnapshot,
    lead: &str,
    excluded: &BTreeSet<String>,
) -> String {
    for fp in &snap.flashpoint_dyads {
        if fp.side_a_hint.contains(&lead.to_string()) {
            if let Some(r) = fp.side_b_hint.iter().find(|x| !excluded.contains(*x)) {
                return r.clone();
            }
        }
        if fp.side_b_hint.contains(&lead.to_string()) {
            if let Some(r) = fp.side_a_hint.iter().find(|x| !excluded.contains(*x)) {
                return r.clone();
            }
        }
    }
    rank_peer_rivals(snap, lead, excluded)
        .into_iter()
        .next()
        .unwrap_or_else(|| "RUS".to_string())
}

fn append_allies_for_side(
    snap: &FrozenForceSnapshot,
    own: &mut Vec<String>,
    opp_lead: &str,
    taken: &mut BTreeSet<String>,
) {
    let Some(lead) = own.first().cloned() else {
        return;
    };
    let mut candidates: Vec<(f64, String)> = snap
        .countries
        .values()
        .filter(|c| !taken.contains(&c.iso3))
        .filter(|c| {
            are_defense_allies(snap, &lead, &c.iso3) && !are_defense_allies(snap, opp_lead, &c.iso3)
        })
        .filter_map(|c| {
            let dk = geodesic_km(snap, &lead, &c.iso3)?;
            let is_guarantor =
                c.deterrence_posture.posture == DeterrencePostureKind::IndependentDeterrent;
            if !is_guarantor && dk > 4_200.0 {
                return None;
            }
            let bonus = if is_guarantor { 2.5 } else { 1.0 };
            Some((bonus * (4_500.0 / (dk + 300.0)), c.iso3.clone()))
        })
        .collect();
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, iso) in candidates.into_iter().take(4) {
        taken.insert(iso.clone());
        own.push(iso);
    }
}

/// Completed coalition roster returned by `complete_parties_around_pins` (`SG-9`).
#[derive(Debug, Clone)]
pub struct CompletedParties {
    pub side_a: Vec<String>,
    pub side_b: Vec<String>,
    pub neutrals: Vec<String>,
    pub rationale: String,
}

/// Completes treaty allies and buffer neutrals around user-pinned countries (`SG-9`) without moving or dropping pins.
pub fn complete_parties_around_pins(
    snap: &FrozenForceSnapshot,
    pinned_a: &[String],
    pinned_b: &[String],
    pinned_n: &[String],
) -> Result<CompletedParties, (String, String)> {
    let mut sa = normalize_iso_list(snap, pinned_a)?;
    let mut sb = normalize_iso_list(snap, pinned_b)?;
    let mut sn = normalize_iso_list(snap, pinned_n)?;
    if sa.iter().any(|x| sb.contains(x)) {
        return Err((
            "COALITION_OVERLAP".to_string(),
            "Side A and Side B cannot share the same country.".to_string(),
        ));
    }
    sn.retain(|x| !sa.contains(x) && !sb.contains(x));
    let mut taken: BTreeSet<String> = sa.iter().chain(&sb).chain(&sn).cloned().collect();

    if sa.is_empty() && !sb.is_empty() {
        let r = find_rival_for_lead(snap, &sb[0], &taken);
        taken.insert(r.clone());
        sa.push(r);
    } else if sb.is_empty() && !sa.is_empty() {
        let r = find_rival_for_lead(snap, &sa[0], &taken);
        taken.insert(r.clone());
        sb.push(r);
    }

    let lead_a = sa[0].clone();
    let lead_b = sb[0].clone();
    if let Some(fp) = snap.flashpoint_dyads.iter().find(|d| {
        (d.side_a_hint.contains(&lead_a) && d.side_b_hint.contains(&lead_b))
            || (d.side_b_hint.contains(&lead_a) && d.side_a_hint.contains(&lead_b))
    }) {
        let (fa, fb) = if fp.side_a_hint.contains(&lead_a) {
            (&fp.side_a_hint, &fp.side_b_hint)
        } else {
            (&fp.side_b_hint, &fp.side_a_hint)
        };
        for m in fa {
            if taken.insert(m.clone()) {
                sa.push(m.clone());
            }
        }
        for m in fb {
            if taken.insert(m.clone()) {
                sb.push(m.clone());
            }
        }
        for n in &fp.neutral_hint {
            if taken.insert(n.clone()) {
                sn.push(n.clone());
            }
        }
    }

    append_allies_for_side(snap, &mut sa, &lead_b, &mut taken);
    append_allies_for_side(snap, &mut sb, &lead_a, &mut taken);
    if sn.is_empty() {
        if let Some(buf) = rank_peer_rivals(snap, &lead_a, &taken).into_iter().next() {
            sn.push(buf);
        }
    }
    let rationale = format!(
        "Completed treaty allies and buffer neutrals around pinned parties ({lead_a} vs {lead_b}) while keeping all user picks locked."
    );
    Ok(CompletedParties {
        side_a: sa,
        side_b: sb,
        neutrals: sn,
        rationale,
    })
}
