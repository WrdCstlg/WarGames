//! Tactical Hughes salvo solver and operational RK4 Lanchester differential solvers (`Ring 1B`).
//! Uses `ChaCha8Rng` exclusively for stochastic tactical hit/intercept draws and IEEE-754 RK4
//! integration for aggregate operational attrition.

use rand_chacha::ChaCha8Rng;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use sim_geodesy::{GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};

/// Draws a deterministic uniform probability in `[0.0, 1.0)` using 53 bits of `ChaCha8Rng` output.
fn sample_unit_f64(rng: &mut ChaCha8Rng) -> f64 {
    let bits53 = rng.next_u64() >> 11;
    (bits53 as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Weapon and defensive point-defense parameters for a tactical Hughes salvo engagement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SalvoWeaponProfile {
    pub munition_sku_id: String,
    pub max_range_m: f64,
    pub base_pk: f32,
    pub defender_intercept_pk: f32,
    pub defender_intercepts_per_hull: u32,
    pub suppression_per_leaker: f32,
}

impl Default for SalvoWeaponProfile {
    fn default() -> Self {
        Self {
            munition_sku_id: "MUN-GENERIC-SALVO".to_string(),
            max_range_m: 300_000.0,
            base_pk: 0.65,
            defender_intercept_pk: 0.30,
            defender_intercepts_per_hull: 1,
            suppression_per_leaker: 0.08,
        }
    }
}

/// Complete shooter/target snapshot passed into `resolve_tactical_salvo`.
#[derive(Debug, Clone, Copy)]
pub struct SalvoEngagementContext {
    pub shooter_pos: Wgs84Coord,
    pub shooter_readiness_pct: f32,
    pub target_pos: Wgs84Coord,
    pub target_hulls: u32,
    pub target_suppression_pct: f32,
    pub salvo_fired: u32,
}

/// Deterministic outcome of a tactical salvo engagement on the WGS-84 ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SalvoResolutionOutcome {
    pub geodesic_range_m: f64,
    pub in_range: bool,
    pub rounds_fired: u32,
    pub rounds_intercepted: u32,
    pub leakers: u32,
    pub effective_hit_probability: f32,
    pub kills_inflicted: u32,
    pub suppression_delta: f32,
}

/// Resolves a Hughes salvo engagement using true WGS-84 ellipsoid range and `ChaCha8Rng` draws.
pub fn resolve_tactical_salvo(
    solver: &Wgs84GeodesicSolver,
    rng: &mut ChaCha8Rng,
    ctx: SalvoEngagementContext,
    weapon: &SalvoWeaponProfile,
) -> SalvoResolutionOutcome {
    let geodesic_range_m = solver.inverse_geodesic_distance_m(ctx.shooter_pos, ctx.target_pos);
    let in_range = geodesic_range_m <= weapon.max_range_m;

    if ctx.salvo_fired == 0 || ctx.target_hulls == 0 || !in_range {
        return SalvoResolutionOutcome {
            geodesic_range_m,
            in_range,
            rounds_fired: ctx.salvo_fired,
            rounds_intercepted: 0,
            leakers: 0,
            effective_hit_probability: 0.0,
            kills_inflicted: 0,
            suppression_delta: 0.0,
        };
    }

    let committed_interceptors = ctx
        .target_hulls
        .saturating_mul(weapon.defender_intercepts_per_hull)
        .min(ctx.salvo_fired);
    let eff_intercept_pk = (f64::from(weapon.defender_intercept_pk.clamp(0.0, 1.0))
        * (1.0 - 0.5 * f64::from(ctx.target_suppression_pct.clamp(0.0, 1.0))))
    .clamp(0.0, 1.0);

    let mut rounds_intercepted = 0u32;
    for _ in 0..committed_interceptors {
        if sample_unit_f64(rng) < eff_intercept_pk {
            rounds_intercepted += 1;
        }
    }

    let leakers = ctx.salvo_fired.saturating_sub(rounds_intercepted);
    let range_factor =
        (1.0 - 0.25 * (geodesic_range_m / weapon.max_range_m.max(1.0))).clamp(0.25, 1.0);
    let eff_pk = (f64::from(weapon.base_pk.clamp(0.0, 1.0))
        * f64::from(ctx.shooter_readiness_pct.clamp(0.1, 1.0))
        * range_factor)
        .clamp(0.0, 1.0);

    let mut raw_hits = 0u32;
    for _ in 0..leakers {
        if sample_unit_f64(rng) < eff_pk {
            raw_hits += 1;
        }
    }

    let kills_inflicted = raw_hits.min(ctx.target_hulls);
    let suppression_delta =
        ((leakers as f32) * weapon.suppression_per_leaker.max(0.0)).clamp(0.0, 1.0);

    SalvoResolutionOutcome {
        geodesic_range_m,
        in_range: true,
        rounds_fired: ctx.salvo_fired,
        rounds_intercepted,
        leakers,
        effective_hit_probability: eff_pk as f32,
        kills_inflicted,
        suppression_delta,
    }
}

/// Differential attrition regime for operational-scale force-on-force adjudication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanchesterLaw {
    /// Aimed direct fire: `dB/dt = -c_red * R`, `dR/dt = -c_blue * B`.
    AimedSquare,
    /// Unobserved area / indirect fire: `dB/dt = -beta_red * B * R`, `dR/dt = -beta_blue * B * R`.
    AreaLinear,
}

/// Input parameters for an operational Lanchester engagement over `duration_s` seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LanchesterEngagementInput {
    pub law: LanchesterLaw,
    pub blue_initial_hulls: u32,
    pub red_initial_hulls: u32,
    /// Blue lethality rate per hull per second (`c_blue` or `beta_blue`).
    pub blue_attrition_coeff_per_s: f64,
    /// Red lethality rate per hull per second (`c_red` or `beta_red`).
    pub red_attrition_coeff_per_s: f64,
    pub blue_cohesion_pct: f32,
    pub red_cohesion_pct: f32,
    pub duration_s: f64,
}

/// Deterministic RK4 outcome of an operational Lanchester engagement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LanchesterEngagementResult {
    pub blue_surviving_exact: f64,
    pub red_surviving_exact: f64,
    pub blue_surviving_hulls: u32,
    pub red_surviving_hulls: u32,
    pub blue_hulls_lost: u32,
    pub red_hulls_lost: u32,
}

/// Evaluates the Lanchester Square Law conserved quantity `c_blue * B^2 - c_red * R^2`.
pub fn lanchester_square_invariant(b: f64, r: f64, eff_c_blue: f64, eff_c_red: f64) -> f64 {
    eff_c_blue * b * b - eff_c_red * r * r
}

fn lanchester_rhs(law: LanchesterLaw, b: f64, r: f64, c_blue: f64, c_red: f64) -> (f64, f64) {
    match law {
        LanchesterLaw::AimedSquare => (-c_red * r, -c_blue * b),
        LanchesterLaw::AreaLinear => (-c_red * b * r, -c_blue * b * r),
    }
}

/// Integrates the operational Lanchester ODE system via deterministic 4th-order Runge-Kutta (RK4),
/// clamping force counts cleanly at `0.0` if annihilation occurs mid-interval.
pub fn solve_lanchester_rk4(input: LanchesterEngagementInput) -> LanchesterEngagementResult {
    let b0 = f64::from(input.blue_initial_hulls);
    let r0 = f64::from(input.red_initial_hulls);
    if input.blue_initial_hulls == 0
        || input.red_initial_hulls == 0
        || input.duration_s <= 0.0
        || !input.duration_s.is_finite()
    {
        return LanchesterEngagementResult {
            blue_surviving_exact: b0,
            red_surviving_exact: r0,
            blue_surviving_hulls: input.blue_initial_hulls,
            red_surviving_hulls: input.red_initial_hulls,
            blue_hulls_lost: 0,
            red_hulls_lost: 0,
        };
    }

    let c_blue = input.blue_attrition_coeff_per_s.max(0.0)
        * f64::from(input.blue_cohesion_pct.clamp(0.0, 1.0));
    let c_red = input.red_attrition_coeff_per_s.max(0.0)
        * f64::from(input.red_cohesion_pct.clamp(0.0, 1.0));

    let substeps = ((input.duration_s / 5.0).ceil() as usize).clamp(32, 4_096);
    let h = input.duration_s / (substeps as f64);

    let mut b = b0;
    let mut r = r0;

    for _ in 0..substeps {
        if b <= 1e-12 || r <= 1e-12 {
            b = b.max(0.0);
            r = r.max(0.0);
            break;
        }

        let (kb1, kr1) = lanchester_rhs(input.law, b, r, c_blue, c_red);
        let b2 = b + 0.5 * h * kb1;
        let r2 = r + 0.5 * h * kr1;

        let (kb2, kr2) = lanchester_rhs(input.law, b2, r2, c_blue, c_red);
        let b3 = b + 0.5 * h * kb2;
        let r3 = r + 0.5 * h * kr2;

        let (kb3, kr3) = lanchester_rhs(input.law, b3, r3, c_blue, c_red);
        let b4 = b + h * kb3;
        let r4 = r + h * kr3;

        let (kb4, kr4) = lanchester_rhs(input.law, b4, r4, c_blue, c_red);

        let next_b = b + (h / 6.0) * (kb1 + 2.0 * kb2 + 2.0 * kb3 + kb4);
        let next_r = r + (h / 6.0) * (kr1 + 2.0 * kr2 + 2.0 * kr3 + kr4);

        // If either force crosses zero in this step, project onto exact conservation boundary
        if next_b <= 0.0 || next_r <= 0.0 {
            if c_blue > 0.0 && c_red > 0.0 {
                match input.law {
                    LanchesterLaw::AimedSquare => {
                        let inv0 = lanchester_square_invariant(b, r, c_blue, c_red);
                        if inv0 >= 0.0 {
                            b = (inv0 / c_blue).sqrt();
                            r = 0.0;
                        } else {
                            b = 0.0;
                            r = ((-inv0) / c_red).sqrt();
                        }
                    }
                    LanchesterLaw::AreaLinear => {
                        let inv_lin = c_blue * b - c_red * r;
                        if inv_lin >= 0.0 {
                            b = inv_lin / c_blue;
                            r = 0.0;
                        } else {
                            b = 0.0;
                            r = (-inv_lin) / c_red;
                        }
                    }
                }
            } else {
                b = next_b.max(0.0);
                r = next_r.max(0.0);
            }
            break;
        }

        b = next_b;
        r = next_r;
    }

    let blue_surviving_hulls = (b.round() as u32).min(input.blue_initial_hulls);
    let red_surviving_hulls = (r.round() as u32).min(input.red_initial_hulls);

    LanchesterEngagementResult {
        blue_surviving_exact: b,
        red_surviving_exact: r,
        blue_surviving_hulls,
        red_surviving_hulls,
        blue_hulls_lost: input.blue_initial_hulls - blue_surviving_hulls,
        red_hulls_lost: input.red_initial_hulls - red_surviving_hulls,
    }
}
