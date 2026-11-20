//! Capability-Derived Operational Doctrine Classifier (`D-029` / `D-035`).
//! Deterministically classifies each side's active operational doctrine and campaign phase
//! solely from force-package composition, force-ratio balance, and `TheaterEngagementPosture`
//! without hardcoding country ISO codes.

use polemos_schemas::{AggregateEquipmentClass, TheaterEngagementPosture};
use serde::{Deserialize, Serialize};
use sim_core::Wgs84Coord;

/// Operational doctrine family derived deterministically from force structure and posture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationalDoctrineKind {
    JointMultiDomainShaping,
    EchelonedFiresAttrition,
    DefenseInDepthDenial,
    ExpeditionarySeaAirControl,
}

impl OperationalDoctrineKind {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::JointMultiDomainShaping => "JointMultiDomainShaping",
            Self::EchelonedFiresAttrition => "EchelonedFiresAttrition",
            Self::DefenseInDepthDenial => "DefenseInDepthDenial",
            Self::ExpeditionarySeaAirControl => "ExpeditionarySeaAirControl",
        }
    }
}

/// Active phase within the side's operational campaign sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignPhaseKind {
    IsrAndSeadShaping,
    FiresPreparation,
    SeaAirControlShaping,
    CombinedArmsManeuver,
    DefenseInDepthHold,
    CounterAttackWindow,
    AmphibiousClosure,
}

impl CampaignPhaseKind {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::IsrAndSeadShaping => "IsrAndSeadShaping",
            Self::FiresPreparation => "FiresPreparation",
            Self::SeaAirControlShaping => "SeaAirControlShaping",
            Self::CombinedArmsManeuver => "CombinedArmsManeuver",
            Self::DefenseInDepthHold => "DefenseInDepthHold",
            Self::CounterAttackWindow => "CounterAttackWindow",
            Self::AmphibiousClosure => "AmphibiousClosure",
        }
    }
}

/// Read-only snapshot of one friendly formation provided to the Ring 2 HTN doctrine planner.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnFormationSnapshot {
    pub entity_id: u64,
    pub faction_id: u16,
    pub equipment_class: Option<AggregateEquipmentClass>,
    pub sidc_2525e: String,
    pub position: Wgs84Coord,
    pub hull_count: u32,
    pub munition_rounds: u32,
    pub fuel_kg: f32,
    pub readiness_pct: f32,
    pub suppression_pct: f32,
    pub cooldown_remaining_s: f32,
    pub primary_sku: String,
    pub secondary_sku: String,
    pub max_speed_mps: f32,
}

/// Perceptually detected enemy track snapshot (`SL-13` FoW compliant; never raw ground truth).
#[derive(Debug, Clone, PartialEq)]
pub struct ObservedEnemyContact {
    pub entity_id: u64,
    pub equipment_class: Option<AggregateEquipmentClass>,
    pub sidc_2525e: String,
    pub position: Wgs84Coord,
    pub estimated_hulls: u32,
}

/// Theater-level context for deterministic ISO-agnostic doctrine classification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OperationalDoctrineContext {
    pub faction_id: u16,
    pub posture: TheaterEngagementPosture,
    pub is_defending_side: bool,
    pub own_combat_power_index: f64,
    pub estimated_enemy_power_index: f64,
    pub sim_elapsed_seconds: f64,
    pub enemy_axis_target: Wgs84Coord,
}

fn equipment_class_power_weight(eq: Option<AggregateEquipmentClass>) -> f64 {
    use AggregateEquipmentClass as E;
    match eq {
        Some(E::AircraftCarrier) => 65.0,
        Some(E::CruiserDestroyer | E::AttackSubmarineNuclearPowered) => 22.0,
        Some(E::FrigateCorvette | E::AttackSubmarineDiesel | E::StrikeBomberConventional) => 14.0,
        Some(E::MultiroleFighter | E::LongRangeSam | E::ConventionalTheaterMissileEw) => 8.5,
        Some(E::AewAndIsrAircraft | E::TankerTransportAircraft | E::AmphibiousSealiftShip) => 6.0,
        Some(E::MultipleLaunchRocketSystem | E::ShortMediumRangeSam | E::AttackHelicopter) => 4.2,
        Some(E::MainBattleTank | E::SelfPropelledArtillery | E::ArmedUcavDroneWing) => 3.0,
        Some(E::InfantryFightingVehicleApc | E::MotorizedLightInfantry) | None => 1.6,
    }
}

/// Computes weighted conventional combat power from a side's live formations.
pub fn compute_formation_power_index(units: &[OwnFormationSnapshot]) -> f64 {
    let mut sum = 0.0;
    for u in units {
        if u.hull_count == 0 {
            continue;
        }
        let w = equipment_class_power_weight(u.equipment_class);
        sum += f64::from(u.hull_count) * w * f64::from(u.readiness_pct.clamp(0.2, 1.0));
    }
    sum.max(1.0)
}

/// Estimates opposing combat power strictly from `SL-13` perceptual tracks (never raw enemy truth, `OBS-16-7`).
pub fn compute_observed_contact_power_index(contacts: &[ObservedEnemyContact]) -> f64 {
    let mut sum = 0.0;
    for c in contacts {
        let w = equipment_class_power_weight(c.equipment_class);
        sum += f64::from(c.estimated_hulls.max(1)) * w * 0.85;
    }
    sum
}

/// Classifies operational doctrine and active campaign phase without referencing country ISO codes.
pub fn classify_operational_doctrine(
    own_units: &[OwnFormationSnapshot],
    enemy_contacts: &[ObservedEnemyContact],
    ctx: &OperationalDoctrineContext,
) -> (OperationalDoctrineKind, CampaignPhaseKind) {
    use AggregateEquipmentClass as E;
    let mut fighter_strike = 0u32;
    let mut isr_aew_ew = 0u32;
    let mut arty_mlrs = 0u32;
    let mut sam_hulls = 0u32;
    let mut ground_maneuver = 0u32;
    let mut naval_combat = 0u32;
    let mut amphib_hulls = 0u32;

    for u in own_units.iter().filter(|u| u.hull_count > 0) {
        match u.equipment_class {
            Some(E::MultiroleFighter | E::StrikeBomberConventional) => {
                fighter_strike += u.hull_count
            }
            Some(
                E::AewAndIsrAircraft
                | E::ArmedUcavDroneWing
                | E::ConventionalTheaterMissileEw
                | E::TankerTransportAircraft,
            ) => isr_aew_ew += u.hull_count,
            Some(E::SelfPropelledArtillery | E::MultipleLaunchRocketSystem) => {
                arty_mlrs += u.hull_count
            }
            Some(E::ShortMediumRangeSam | E::LongRangeSam) => sam_hulls += u.hull_count,
            Some(
                E::MainBattleTank
                | E::InfantryFightingVehicleApc
                | E::MotorizedLightInfantry
                | E::AttackHelicopter,
            ) => ground_maneuver += u.hull_count,
            Some(
                E::AircraftCarrier
                | E::CruiserDestroyer
                | E::FrigateCorvette
                | E::AttackSubmarineDiesel
                | E::AttackSubmarineNuclearPowered,
            ) => naval_combat += u.hull_count,
            Some(E::AmphibiousSealiftShip) => amphib_hulls += u.hull_count,
            None => ground_maneuver += u.hull_count,
        }
    }

    let enemy_sam_or_sea_denial: u32 = enemy_contacts
        .iter()
        .filter(|c| {
            matches!(
                c.equipment_class,
                Some(
                    E::ShortMediumRangeSam
                        | E::LongRangeSam
                        | E::CruiserDestroyer
                        | E::FrigateCorvette
                        | E::AttackSubmarineDiesel
                        | E::AttackSubmarineNuclearPowered
                )
            ) || c.sidc_2525e.contains("1401")
        })
        .map(|c| c.estimated_hulls.max(1))
        .sum();

    let outnumbered_ratio = ctx.estimated_enemy_power_index / ctx.own_combat_power_index.max(1.0);
    if ctx.is_defending_side || outnumbered_ratio >= 1.8 {
        let phase = if ctx.sim_elapsed_seconds >= 3_600.0 && outnumbered_ratio <= 1.25 {
            CampaignPhaseKind::CounterAttackWindow
        } else {
            CampaignPhaseKind::DefenseInDepthHold
        };
        return (OperationalDoctrineKind::DefenseInDepthDenial, phase);
    }

    if ctx.posture == TheaterEngagementPosture::PeripheryExpeditionary
        || (naval_combat > 0 && (amphib_hulls > 0 || ground_maneuver == 0))
    {
        let phase = if ctx.sim_elapsed_seconds >= 2_400.0 && enemy_sam_or_sea_denial <= 6 {
            CampaignPhaseKind::AmphibiousClosure
        } else {
            CampaignPhaseKind::SeaAirControlShaping
        };
        return (OperationalDoctrineKind::ExpeditionarySeaAirControl, phase);
    }

    let air_shaping_capable = fighter_strike > 0
        && (isr_aew_ew > 0 || (arty_mlrs + sam_hulls) <= fighter_strike.saturating_mul(3));
    if air_shaping_capable {
        let phase = if ctx.sim_elapsed_seconds < 1_800.0
            || (ctx.sim_elapsed_seconds < 3_600.0 && enemy_sam_or_sea_denial > 8)
        {
            CampaignPhaseKind::IsrAndSeadShaping
        } else {
            CampaignPhaseKind::CombinedArmsManeuver
        };
        return (OperationalDoctrineKind::JointMultiDomainShaping, phase);
    }

    let phase = if ctx.sim_elapsed_seconds < 1_200.0 && (arty_mlrs + sam_hulls) > 0 {
        CampaignPhaseKind::FiresPreparation
    } else {
        CampaignPhaseKind::CombinedArmsManeuver
    };
    (OperationalDoctrineKind::EchelonedFiresAttrition, phase)
}
