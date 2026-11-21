//! Ring 0 Open-Source Force Data, Provenance & Coalition Domain Types (`D-017`..`D-023`).
//! Pure data contracts compiling cleanly on both native targets and `wasm32-unknown-unknown`.

use serde::{Deserialize, Serialize};

/// Confidence tier attached to every quantitative `SourcedValue` (`GWS-5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SourceConfidence {
    Low,
    Likely,
    High,
}

/// Five-tier data storage and epistemic provenance taxonomy (`D-017` / `D-043`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DataSourceTier {
    #[serde(rename = "MODEL_PRIOR")]
    ModelPrior,
    #[serde(rename = "BUNDLED")]
    Bundled,
    #[serde(rename = "ANALYST_AUTHORED")]
    AnalystAuthored,
    #[serde(rename = "LOCAL_IMPORT")]
    LocalImport,
    #[serde(rename = "INSTITUTION_IMPORT")]
    InstitutionImport,
}

impl DataSourceTier {
    /// Deterministic precedence rank (`D-023` / `D-043`:
    /// `INSTITUTION_IMPORT > LOCAL_IMPORT > ANALYST_AUTHORED > BUNDLED > MODEL_PRIOR`).
    pub const fn precedence_rank(self) -> u8 {
        match self {
            Self::ModelPrior => 0,
            Self::Bundled => 1,
            Self::AnalystAuthored => 2,
            Self::LocalImport => 3,
            Self::InstitutionImport => 4,
        }
    }
}

/// Every quantitative parameter rendered or simulated in Phase 9 (`GWS-5`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedValue {
    pub value: f64,
    pub low: f64,
    pub high: f64,
    pub source_id: String,
    pub locator: String,
    pub retrieved_on: String,
    pub confidence: SourceConfidence,
    pub tier: DataSourceTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_year: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Canonical 20-class conventional equipment taxonomy (`D-027`, `NoWmdInvariant` compliant).
/// Propulsion-only `AttackSubmarineNuclearPowered` (`SSN`) carries conventional torpedoes/missiles only;
/// `SSBN`, `ICBM`, and `SLBM` strategic delivery systems are excluded and rejected in Ring 1A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AggregateEquipmentClass {
    MainBattleTank,
    InfantryFightingVehicleApc,
    MotorizedLightInfantry,
    SelfPropelledArtillery,
    MultipleLaunchRocketSystem,
    ShortMediumRangeSam,
    LongRangeSam,
    ConventionalTheaterMissileEw,
    MultiroleFighter,
    StrikeBomberConventional,
    AttackHelicopter,
    ArmedUcavDroneWing,
    AewAndIsrAircraft,
    TankerTransportAircraft,
    AircraftCarrier,
    CruiserDestroyer,
    FrigateCorvette,
    AmphibiousSealiftShip,
    AttackSubmarineDiesel,
    AttackSubmarineNuclearPowered,
}

impl AggregateEquipmentClass {
    pub const ALL: [Self; 20] = [
        Self::MainBattleTank,
        Self::InfantryFightingVehicleApc,
        Self::MotorizedLightInfantry,
        Self::SelfPropelledArtillery,
        Self::MultipleLaunchRocketSystem,
        Self::ShortMediumRangeSam,
        Self::LongRangeSam,
        Self::ConventionalTheaterMissileEw,
        Self::MultiroleFighter,
        Self::StrikeBomberConventional,
        Self::AttackHelicopter,
        Self::ArmedUcavDroneWing,
        Self::AewAndIsrAircraft,
        Self::TankerTransportAircraft,
        Self::AircraftCarrier,
        Self::CruiserDestroyer,
        Self::FrigateCorvette,
        Self::AmphibiousSealiftShip,
        Self::AttackSubmarineDiesel,
        Self::AttackSubmarineNuclearPowered,
    ];

    /// Short conventional class code free of prohibited WMD substrings (`crates/sim-invariants/src/wmd_gate.rs`).
    pub const fn class_code(self) -> &'static str {
        match self {
            Self::MainBattleTank => "CLS-MBT",
            Self::InfantryFightingVehicleApc => "CLS-IFV-APC",
            Self::MotorizedLightInfantry => "CLS-INF-BDE",
            Self::SelfPropelledArtillery => "CLS-SP-ARTY",
            Self::MultipleLaunchRocketSystem => "CLS-MLRS",
            Self::ShortMediumRangeSam => "CLS-SHORAD-MRSAM",
            Self::LongRangeSam => "CLS-LRSAM",
            Self::ConventionalTheaterMissileEw => "CLS-CONV-SRBM-EW",
            Self::MultiroleFighter => "CLS-FIGHTER",
            Self::StrikeBomberConventional => "CLS-STRIKE-CONV",
            Self::AttackHelicopter => "CLS-ATK-HELO",
            Self::ArmedUcavDroneWing => "CLS-UCAV-ISR",
            Self::AewAndIsrAircraft => "CLS-AEW-ISR",
            Self::TankerTransportAircraft => "CLS-TANKER-LIFT",
            Self::AircraftCarrier => "CLS-CV-CVN",
            Self::CruiserDestroyer => "CLS-CG-DDG",
            Self::FrigateCorvette => "CLS-FFG-FSG",
            Self::AmphibiousSealiftShip => "CLS-AMPHIB-LIFT",
            Self::AttackSubmarineDiesel => "CLS-SSK",
            Self::AttackSubmarineNuclearPowered => "CLS-SSN",
        }
    }

    pub const fn service_branch(self) -> ServiceBranchKind {
        match self {
            Self::MainBattleTank
            | Self::InfantryFightingVehicleApc
            | Self::MotorizedLightInfantry
            | Self::SelfPropelledArtillery
            | Self::MultipleLaunchRocketSystem => ServiceBranchKind::GroundForces,
            Self::MultiroleFighter
            | Self::StrikeBomberConventional
            | Self::AttackHelicopter
            | Self::ArmedUcavDroneWing
            | Self::AewAndIsrAircraft
            | Self::TankerTransportAircraft => ServiceBranchKind::AirForce,
            Self::AircraftCarrier
            | Self::CruiserDestroyer
            | Self::FrigateCorvette
            | Self::AmphibiousSealiftShip
            | Self::AttackSubmarineDiesel
            | Self::AttackSubmarineNuclearPowered => ServiceBranchKind::NavalForces,
            Self::ShortMediumRangeSam | Self::LongRangeSam | Self::ConventionalTheaterMissileEw => {
                ServiceBranchKind::JointEnablers
            }
        }
    }

    pub const fn is_heavy_continental_ground(self) -> bool {
        matches!(
            self,
            Self::MainBattleTank
                | Self::InfantryFightingVehicleApc
                | Self::SelfPropelledArtillery
                | Self::MultipleLaunchRocketSystem
        )
    }

    pub const fn domain_name(self) -> &'static str {
        match self {
            Self::MainBattleTank
            | Self::InfantryFightingVehicleApc
            | Self::MotorizedLightInfantry
            | Self::SelfPropelledArtillery
            | Self::MultipleLaunchRocketSystem
            | Self::ShortMediumRangeSam
            | Self::LongRangeSam
            | Self::ConventionalTheaterMissileEw => "Land",
            Self::MultiroleFighter
            | Self::StrikeBomberConventional
            | Self::AttackHelicopter
            | Self::ArmedUcavDroneWing
            | Self::AewAndIsrAircraft
            | Self::TankerTransportAircraft => "Air",
            Self::AircraftCarrier
            | Self::CruiserDestroyer
            | Self::FrigateCorvette
            | Self::AmphibiousSealiftShip => "MaritimeSurface",
            Self::AttackSubmarineDiesel | Self::AttackSubmarineNuclearPowered => "Subsurface",
        }
    }
}

/// Strategic nuclear deterrence posture modeled strictly as a conventional war-termination factor (`D-019`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeterrencePostureKind {
    IndependentDeterrent,
    ExtendedUmbrella,
    ConventionalOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeterrencePosture {
    pub posture: DeterrencePostureKind,
    #[serde(default)]
    pub umbrella_guarantor_iso3: Option<String>,
    pub existential_threat_threshold: SourcedValue,
    pub doctrine_note: String,
    pub source_id: String,
    pub locator: String,
    pub retrieved_on: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationalResourcesRealm {
    pub population: SourcedValue,
    pub gdp_usd: SourcedValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub urban_population: Option<SourcedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iron_steel_tons: Option<SourcedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_energy_pec: Option<SourcedValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationalPerformanceRealm {
    pub mobilization_capacity: SourcedValue,
    pub c2_readiness_index: SourcedValue,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilitaryCapabilityRealm {
    pub active_personnel: SourcedValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserve_personnel: Option<SourcedValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub military_expenditure_usd: Option<SourcedValue>,
    pub military_expenditure_pct_gdp: SourcedValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cinc_score: Option<SourcedValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompetingFieldEstimate {
    pub field_key: String,
    pub estimate: SourcedValue,
}

/// Three-realm country profile (`Tellis MR-1110` + `COW CINC` + `D-019` deterrence).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountryProfile {
    pub iso3: String,
    pub name: String,
    pub region: String,
    #[serde(default)]
    pub cow_ccode: Option<u16>,
    #[serde(default)]
    pub gw_code: Option<u16>,
    pub capital_lat_deg: f64,
    pub capital_lon_deg: f64,
    pub as_of_year: u16,
    #[serde(default)]
    pub is_stale_snapshot: bool,
    pub national_resources: NationalResourcesRealm,
    pub national_performance: NationalPerformanceRealm,
    pub military_capability: MilitaryCapabilityRealm,
    pub service_branches: Vec<String>,
    pub deterrence_posture: DeterrencePosture,
    #[serde(default)]
    pub competing_estimates: Vec<CompetingFieldEstimate>,
}

pub use crate::coalition_scenario::{
    CoalitionScenario, CoalitionSideSpec, DataManifest, DatasetManifestEntry, ForceInventory,
    ForceInventoryEntry, FrontClassCommitment, SelectionRuleKind, ServiceBranchKind,
    SessionPurposeKind, TheaterEngagementPosture,
};
