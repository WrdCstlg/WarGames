//! COW CINC Six-Indicator Shares, User-Weighted Open Composite Index, Tellis 3-Realm Contrast,
//! and Boulding WGS-84 Loss-of-Strength Gradient (`GW-T04` / `UC-1`).

use polemos_schemas::{CountryProfile, DeterrencePostureKind};
use serde::{Deserialize, Serialize};
use sim_core::SimCoreError;
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::BTreeMap;

/// Six Correlates of War (COW) National Material Capabilities (`NMC v7.0`) indicators for one state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CowNmcSixIndicators {
    pub iso3: String,
    pub total_pop: f64,
    pub urban_pop: f64,
    pub iron_steel: f64,
    pub primary_energy: f64,
    pub mil_personnel: f64,
    pub mil_expenditure: f64,
}

/// Exact six-component system shares and CINC score (`Singer, Bremer & Stuckey 1972`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CowCincShareResult {
    pub iso3: String,
    pub tpop_share: f64,
    pub upop_share: f64,
    pub irst_share: f64,
    pub pec_share: f64,
    pub milper_share: f64,
    pub milex_share: f64,
    pub cinc: f64,
}

/// Caller-supplied transparent weights for the Open Composite Index (never hidden, never labeled GFP).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpenIndexWeights {
    pub gdp_weight: f64,
    pub population_weight: f64,
    pub personnel_weight: f64,
    pub expenditure_weight: f64,
    pub readiness_weight: f64,
    pub mobilization_weight: f64,
}

impl Default for OpenIndexWeights {
    fn default() -> Self {
        Self {
            gdp_weight: 0.20,
            population_weight: 0.10,
            personnel_weight: 0.20,
            expenditure_weight: 0.20,
            readiness_weight: 0.15,
            mobilization_weight: 0.15,
        }
    }
}

/// Static balance row combining COW CINC, Open Composite Index, Tellis (`MR-1110`) 3-realm scores,
/// and `D-019` deterrence context (`UC-1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountryBalanceRow {
    pub iso3: String,
    pub name: String,
    pub as_of_year: u16,
    pub deterrence_posture: DeterrencePostureKind,
    pub existential_threat_threshold: f64,
    pub tellis_resources_score: f64,
    pub tellis_performance_score: f64,
    pub tellis_military_score: f64,
    pub cinc_or_proxy_share: f64,
    pub open_composite_score: f64,
}

/// Computes exact COW CINC (`mean` of 6 system shares) across a state roster.
pub fn compute_cow_cinc_shares(
    rows: &[CowNmcSixIndicators],
) -> Result<BTreeMap<String, CowCincShareResult>, SimCoreError> {
    if rows.is_empty() {
        return Err(SimCoreError::PersistenceError(
            "COW NMC roster cannot be empty".to_string(),
        ));
    }
    let mut totals = [0.0_f64; 6];
    for r in rows {
        let vals = [
            r.total_pop,
            r.urban_pop,
            r.iron_steel,
            r.primary_energy,
            r.mil_personnel,
            r.mil_expenditure,
        ];
        if vals.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(SimCoreError::PersistenceError(format!(
                "invalid negative or non-finite NMC indicator on `{}`",
                r.iso3
            )));
        }
        for (acc, v) in totals.iter_mut().zip(vals) {
            *acc += v;
        }
    }
    if totals.iter().any(|t| *t <= 0.0) {
        return Err(SimCoreError::PersistenceError(
            "system total for every COW NMC indicator must be strictly positive".to_string(),
        ));
    }

    let mut out = BTreeMap::new();
    for r in rows {
        let s0 = r.total_pop / totals[0];
        let s1 = r.urban_pop / totals[1];
        let s2 = r.iron_steel / totals[2];
        let s3 = r.primary_energy / totals[3];
        let s4 = r.mil_personnel / totals[4];
        let s5 = r.mil_expenditure / totals[5];
        let cinc = (s0 + s1 + s2 + s3 + s4 + s5) / 6.0;
        out.insert(
            r.iso3.clone(),
            CowCincShareResult {
                iso3: r.iso3.clone(),
                tpop_share: s0,
                upop_share: s1,
                irst_share: s2,
                pec_share: s3,
                milper_share: s4,
                milex_share: s5,
                cinc,
            },
        );
    }
    Ok(out)
}

fn milex_usd_estimate(p: &CountryProfile) -> f64 {
    if let Some(m) = &p.military_capability.military_expenditure_usd {
        m.value.max(0.0)
    } else {
        (p.national_resources.gdp_usd.value.max(0.0)
            * (p.military_capability
                .military_expenditure_pct_gdp
                .value
                .max(0.0)
                / 100.0))
            .max(0.0)
    }
}

/// Computes Tellis (`MR-1110`) 3-realm indices, CINC/proxy shares, and user-weighted Open Composite Index.
pub fn compute_open_composite_index(
    profiles: &[CountryProfile],
    weights: &OpenIndexWeights,
) -> Result<Vec<CountryBalanceRow>, SimCoreError> {
    if profiles.is_empty() {
        return Err(SimCoreError::PersistenceError(
            "CountryProfile slice cannot be empty".to_string(),
        ));
    }
    let w_arr = [
        weights.gdp_weight,
        weights.population_weight,
        weights.personnel_weight,
        weights.expenditure_weight,
        weights.readiness_weight,
        weights.mobilization_weight,
    ];
    if w_arr.iter().any(|w| !w.is_finite() || *w < 0.0) {
        return Err(SimCoreError::PersistenceError(
            "OpenIndexWeights must be finite and non-negative".to_string(),
        ));
    }
    let w_sum: f64 = w_arr.iter().sum();
    if w_sum <= 0.0 {
        return Err(SimCoreError::PersistenceError(
            "OpenIndexWeights sum must be > 0".to_string(),
        ));
    }

    let max_gdp = profiles
        .iter()
        .map(|p| p.national_resources.gdp_usd.value.max(1.0))
        .fold(1.0_f64, f64::max);
    let max_pop = profiles
        .iter()
        .map(|p| p.national_resources.population.value.max(1.0))
        .fold(1.0_f64, f64::max);
    let max_per = profiles
        .iter()
        .map(|p| p.military_capability.active_personnel.value.max(1.0))
        .fold(1.0_f64, f64::max);
    let max_mex = profiles
        .iter()
        .map(|p| milex_usd_estimate(p).max(1.0))
        .fold(1.0_f64, f64::max);

    let sum_gdp: f64 = profiles
        .iter()
        .map(|p| p.national_resources.gdp_usd.value.max(0.0))
        .sum();
    let sum_pop: f64 = profiles
        .iter()
        .map(|p| p.national_resources.population.value.max(0.0))
        .sum();
    let sum_per: f64 = profiles
        .iter()
        .map(|p| p.military_capability.active_personnel.value.max(0.0))
        .sum();
    let sum_mex: f64 = profiles.iter().map(milex_usd_estimate).sum();

    let mut rows = Vec::with_capacity(profiles.len());
    for p in profiles {
        let gdp_n = (p.national_resources.gdp_usd.value.max(0.0) / max_gdp).clamp(0.0, 1.0);
        let pop_n = (p.national_resources.population.value.max(0.0) / max_pop).clamp(0.0, 1.0);
        let per_n =
            (p.military_capability.active_personnel.value.max(0.0) / max_per).clamp(0.0, 1.0);
        let mex_n = (milex_usd_estimate(p) / max_mex).clamp(0.0, 1.0);
        let rdy_n = p
            .national_performance
            .c2_readiness_index
            .value
            .clamp(0.0, 1.0);
        let mob_n = p
            .national_performance
            .mobilization_capacity
            .value
            .clamp(0.0, 1.0);

        let tellis_res = 0.65 * gdp_n + 0.35 * pop_n;
        let tellis_perf = 0.55 * rdy_n + 0.45 * mob_n;
        let tellis_mil = 0.45 * per_n + 0.55 * mex_n;

        let cinc_proxy = if let Some(c) = &p.military_capability.cinc_score {
            c.value.clamp(0.0, 1.0)
        } else {
            let sg = p.national_resources.gdp_usd.value.max(0.0) / sum_gdp.max(1.0);
            let sp = p.national_resources.population.value.max(0.0) / sum_pop.max(1.0);
            let sm = p.military_capability.active_personnel.value.max(0.0) / sum_per.max(1.0);
            let sx = milex_usd_estimate(p) / sum_mex.max(1.0);
            (sg + sp + sm + sx) / 4.0
        };

        let composite = (w_arr[0] * gdp_n
            + w_arr[1] * pop_n
            + w_arr[2] * per_n
            + w_arr[3] * mex_n
            + w_arr[4] * rdy_n
            + w_arr[5] * mob_n)
            / w_sum;

        rows.push(CountryBalanceRow {
            iso3: p.iso3.clone(),
            name: p.name.clone(),
            as_of_year: p.as_of_year,
            deterrence_posture: p.deterrence_posture.posture,
            existential_threat_threshold: p.deterrence_posture.existential_threat_threshold.value,
            tellis_resources_score: tellis_res,
            tellis_performance_score: tellis_perf,
            tellis_military_score: tellis_mil,
            cinc_or_proxy_share: cinc_proxy,
            open_composite_score: composite,
        });
    }
    rows.sort_by(|a, b| {
        b.open_composite_score
            .partial_cmp(&a.open_composite_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.iso3.cmp(&b.iso3))
    });
    Ok(rows)
}

/// Computes Boulding (`1962`) Loss-of-Strength Gradient `(distance_km, lsg_multiplier)` via WGS-84 Vincenty geodesy.
pub fn compute_boulding_lsg_multiplier(
    capital: Wgs84Coord,
    theater_center: Wgs84Coord,
    decay_per_1000km: f64,
) -> Result<(f64, f64), SimCoreError> {
    if !decay_per_1000km.is_finite() || !(0.0..=1.0).contains(&decay_per_1000km) {
        return Err(SimCoreError::PersistenceError(
            "decay_per_1000km must be finite in [0.0, 1.0]".to_string(),
        ));
    }
    let solver = Wgs84GeodesicSolver;
    let dist_km = solver.inverse_geodesic_distance_m(capital, theater_center) / 1_000.0;
    let mult = (-decay_per_1000km * (dist_km / 1_000.0))
        .exp()
        .clamp(0.12, 1.0);
    Ok((dist_km, mult))
}
