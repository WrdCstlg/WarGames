//! Multi-scale WGS-84 ellipsoid waypoint kinematics and fuel-burn integrator (`Ring 1B`).

use serde::{Deserialize, Serialize};
use sim_geodesy::{EcefVec3, GeodesicSolver, Wgs84Coord, Wgs84GeodesicSolver};
use std::collections::VecDeque;

/// Multi-scale simulation resolution tier matching `polemos.wire.ScaleTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SimulationScaleTier {
    /// Meter-level, 1-second tactical kinematics and salvo engagements.
    Tactical,
    /// Formation-level, 5-minute operational maneuvers and Lanchester engagements.
    Operational,
    /// Theater-level, 24-hour strategic mobilization and sustainment.
    Strategic,
}

impl SimulationScaleTier {
    /// Returns the canonical integration time-step `dt` in seconds for this scale tier.
    pub const fn default_tick_seconds(self) -> f64 {
        match self {
            Self::Tactical => 1.0,
            Self::Operational => 300.0,
            Self::Strategic => 86_400.0,
        }
    }
}

/// Result of advancing a unit along its geodesic waypoint queue for one tick.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KinematicsStepOutcome {
    pub new_position: Wgs84Coord,
    pub velocity_ecef: EcefVec3,
    pub distance_traveled_m: f64,
    pub fuel_burned_kg: f32,
    pub waypoints_completed: usize,
}

/// Parameters governing one unit's geodesic movement step.
#[derive(Debug, Clone, Copy)]
pub struct KinematicsStepParams {
    pub current_pos: Wgs84Coord,
    pub ordered_speed_mps: f32,
    pub dt_seconds: f64,
    pub hull_count: u32,
    pub available_fuel_kg: f32,
    pub fuel_burn_kg_per_km_per_hull: f32,
}

/// Advances a unit along its `waypoints` queue on the WGS-84 ellipsoid, clamping movement
/// by available fuel and computing the resulting 3D ECEF velocity vector.
pub fn advance_geodesic_waypoints(
    solver: &Wgs84GeodesicSolver,
    params: KinematicsStepParams,
    waypoints: &mut VecDeque<Wgs84Coord>,
) -> KinematicsStepOutcome {
    if params.dt_seconds <= 0.0
        || !params.dt_seconds.is_finite()
        || params.ordered_speed_mps <= 0.0
        || !params.ordered_speed_mps.is_finite()
        || params.hull_count == 0
        || params.available_fuel_kg <= 0.0
        || waypoints.is_empty()
    {
        return KinematicsStepOutcome {
            new_position: params.current_pos,
            velocity_ecef: EcefVec3::ZERO,
            distance_traveled_m: 0.0,
            fuel_burned_kg: 0.0,
            waypoints_completed: 0,
        };
    }

    let burn_rate_kg_per_m = (f64::from(params.fuel_burn_kg_per_km_per_hull.max(0.0))
        * f64::from(params.hull_count))
        / 1_000.0;
    let max_kinematic_dist_m = f64::from(params.ordered_speed_mps) * params.dt_seconds;
    let max_fuel_dist_m = if burn_rate_kg_per_m > 1e-12 {
        f64::from(params.available_fuel_kg) / burn_rate_kg_per_m
    } else {
        max_kinematic_dist_m
    };

    let mut remaining_budget_m = max_kinematic_dist_m.min(max_fuel_dist_m);
    let mut pos = params.current_pos;
    let mut total_dist_m = 0.0f64;
    let mut waypoints_completed = 0usize;

    while remaining_budget_m > 1e-6 {
        let Some(&target_wp) = waypoints.front() else {
            break;
        };

        let inv = solver.inverse_geodesic(pos, target_wp);
        if inv.distance_m <= remaining_budget_m + 1e-6 {
            pos = target_wp;
            total_dist_m += inv.distance_m;
            remaining_budget_m = (remaining_budget_m - inv.distance_m).max(0.0);
            waypoints.pop_front();
            waypoints_completed += 1;
        } else {
            let fraction = (remaining_budget_m / inv.distance_m).clamp(0.0, 1.0);
            let interp_alt_m = pos.alt_m + fraction * (target_wp.alt_m - pos.alt_m);
            if let Ok(mut projected) =
                solver.direct_geodesic_point(pos, inv.initial_azimuth_deg, remaining_budget_m)
            {
                projected.alt_m = interp_alt_m;
                pos = projected;
            }
            total_dist_m += remaining_budget_m;
            break;
        }
    }

    let raw_burn_kg = (total_dist_m * burn_rate_kg_per_m) as f32;
    let fuel_burned_kg = raw_burn_kg.clamp(0.0, params.available_fuel_kg);

    let prev_ecef = params.current_pos.to_ecef();
    let next_ecef = pos.to_ecef();
    let velocity_ecef = EcefVec3 {
        x_m: (next_ecef.x_m - prev_ecef.x_m) / params.dt_seconds,
        y_m: (next_ecef.y_m - prev_ecef.y_m) / params.dt_seconds,
        z_m: (next_ecef.z_m - prev_ecef.z_m) / params.dt_seconds,
    };

    KinematicsStepOutcome {
        new_position: pos,
        velocity_ecef,
        distance_traveled_m: total_dist_m,
        fuel_burned_kg,
        waypoints_completed,
    }
}
