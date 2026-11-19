//! 20-Class Capability & Standoff Kinematic Matrix (`D-027` / `D-035`).
//! Pure deterministic Rust (`wasm32-unknown-unknown` clean); zero I/O and zero `HashMap`/`HashSet`.

use polemos_schemas::AggregateEquipmentClass;
use serde::{Deserialize, Serialize};

pub const MASK_GROUND: u8 = 0b0_0001;
pub const MASK_AIR_LOW: u8 = 0b0_0010;
pub const MASK_AIR_HIGH: u8 = 0b0_0100;
pub const MASK_SURFACE_MARITIME: u8 = 0b0_1000;
pub const MASK_SUBSURFACE: u8 = 0b1_0000;
pub const MASK_ALL_BANDS: u8 = 0b1_1111;

const K_120: &str = "SKU-120MM-APFSDS";
const K_JAV: &str = "SKU-FGM148-JAVELIN";
const K_155: &str = "SKU-155MM-EXCALIBUR";
const K_152: &str = "SKU-152MM-KRASNOPOL";
const K_M31: &str = "SKU-M31-GMLRS";
const K_PRM: &str = "SKU-PRSM-CONV";
const K_SM6: &str = "SKU-SM6-DUAL2";
const K_HARM: &str = "SKU-AGM88G-AARGM";
const K_120D: &str = "SKU-AIM120D";
const K_R77: &str = "SKU-R77-1";
const K_JSM: &str = "SKU-AGM158B-JASSM";
const K_LRA: &str = "SKU-LRASM-CONV";
const K_NSM: &str = "SKU-RGM184-NSM";
const K_YJ18: &str = "SKU-YJ18-ASCM";
const K_KH35: &str = "SKU-KH35U-CONV";
const K_MK48: &str = "SKU-MK48-ADCAP";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetEngagementBand {
    Ground,
    AirLowRotaryUcav,
    AirHighFixedWing,
    SurfaceMaritime,
    Subsurface,
}

impl TargetEngagementBand {
    pub const fn bit(self) -> u8 {
        match self {
            Self::Ground => MASK_GROUND,
            Self::AirLowRotaryUcav => MASK_AIR_LOW,
            Self::AirHighFixedWing => MASK_AIR_HIGH,
            Self::SurfaceMaritime => MASK_SURFACE_MARITIME,
            Self::Subsurface => MASK_SUBSURFACE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassCapabilityProfile {
    pub march_speed_mps: f32,
    pub combat_speed_mps: f32,
    pub surface_sensor_m: f64,
    pub air_sensor_m: f64,
    pub subsurface_sensor_m: f64,
    pub min_range_m: f64,
    pub effective_range_m: f64,
    pub max_range_m: f64,
    pub salvo_per_hull: u32,
    pub reload_cooldown_s: f32,
    pub default_alt_m: f64,
    pub fuel_per_hull_kg: f32,
    pub fuel_burn_kg_per_km_per_hull: f32,
    pub rounds_per_hull: u32,
    pub own_band: TargetEngagementBand,
    pub target_domain_mask: u8,
    pub primary_blue_sku: &'static str,
    pub secondary_blue_sku: &'static str,
    pub primary_red_sku: &'static str,
    pub secondary_red_sku: &'static str,
    pub branch_label: &'static str,
    pub sidc_suffix: &'static str,
}

// Columns: [march_mps, combat_mps, surf_km, air_km, sub_km, min_km, eff_km, max_km, salvo, cd_s, alt_m, fuel_kg, burn_kg_km, rounds]
const NUM_TABLE: [[f64; 14]; 20] = [
    [
        15.5, 11.5, 18.0, 6.0, 0.0, 0.1, 4.5, 18.0, 2.0, 45.0, 60.0, 1500.0, 3.8, 36.0,
    ],
    [
        17.5, 12.5, 16.0, 8.0, 0.0, 0.05, 4.0, 18.0, 2.0, 40.0, 58.0, 950.0, 2.4, 32.0,
    ],
    [
        12.0, 5.5, 15.0, 7.5, 0.0, 0.05, 4.2, 18.0, 2.0, 45.0, 55.0, 720.0, 1.6, 28.0,
    ],
    [
        14.5, 8.5, 26.0, 0.0, 0.0, 4.0, 28.0, 45.0, 3.0, 90.0, 65.0, 1250.0, 2.9, 36.0,
    ],
    [
        16.5, 9.5, 38.0, 0.0, 0.0, 12.0, 75.0, 92.0, 4.0, 150.0, 68.0, 1600.0, 3.1, 24.0,
    ],
    [
        14.0, 9.0, 20.0, 95.0, 0.0, 1.0, 42.0, 75.0, 3.0, 60.0, 75.0, 1800.0, 2.5, 20.0,
    ],
    [
        10.5, 4.0, 38.0, 295.0, 0.0, 5.0, 190.0, 290.0, 4.0, 90.0, 85.0, 3600.0, 3.2, 24.0,
    ],
    [
        13.5, 6.0, 280.0, 240.0, 0.0, 25.0, 280.0, 380.0, 3.0, 180.0, 80.0, 4200.0, 3.0, 16.0,
    ],
    [
        285.0, 255.0, 185.0, 245.0, 0.0, 2.0, 135.0, 220.0, 3.0, 180.0, 9000.0, 5200.0, 4.1, 8.0,
    ],
    [
        255.0, 235.0, 240.0, 140.0, 0.0, 30.0, 560.0, 925.0, 4.0, 300.0, 10200.0, 24000.0, 6.5,
        12.0,
    ],
    [
        68.0, 48.0, 34.0, 24.0, 0.0, 0.3, 10.0, 18.0, 3.0, 90.0, 320.0, 1400.0, 2.2, 16.0,
    ],
    [
        82.0, 58.0, 175.0, 95.0, 0.0, 1.0, 34.0, 45.0, 2.0, 120.0, 4200.0, 1800.0, 1.4, 8.0,
    ],
    [
        225.0, 195.0, 380.0, 480.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 9800.0, 32000.0, 4.5, 0.0,
    ],
    [
        230.0, 200.0, 95.0, 115.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 9200.0, 58000.0, 4.8, 0.0,
    ],
    [
        15.5, 14.0, 340.0, 390.0, 65.0, 10.0, 290.0, 560.0, 6.0, 150.0, 0.0, 120000.0, 11.0, 72.0,
    ],
    [
        16.0, 14.5, 245.0, 325.0, 55.0, 5.0, 220.0, 370.0, 6.0, 120.0, 0.0, 80000.0, 9.5, 64.0,
    ],
    [
        15.5, 14.0, 165.0, 195.0, 50.0, 4.0, 140.0, 220.0, 4.0, 120.0, 0.0, 55000.0, 7.8, 40.0,
    ],
    [
        11.5, 9.5, 95.0, 110.0, 20.0, 2.0, 35.0, 75.0, 2.0, 150.0, 0.0, 75000.0, 9.0, 16.0,
    ],
    [
        9.5, 6.0, 95.0, 0.0, 85.0, 1.5, 38.0, 55.0, 4.0, 180.0, -95.0, 28000.0, 4.0, 20.0,
    ],
    [
        14.5, 10.5, 135.0, 0.0, 120.0, 2.0, 45.0, 220.0, 4.0, 160.0, -120.0, 65000.0, 2.5, 28.0,
    ],
];

const SKU_TABLE: [[&str; 4]; 20] = [
    [K_120, K_JAV, K_120, K_JAV],
    [K_JAV, K_120, K_JAV, K_120],
    [K_JAV, K_120, K_JAV, K_120],
    [K_155, K_155, K_155, K_152],
    [K_M31, K_PRM, K_M31, K_PRM],
    [K_SM6, K_SM6, K_SM6, K_SM6],
    [K_SM6, K_SM6, K_SM6, K_SM6],
    [K_PRM, K_HARM, K_PRM, K_HARM],
    [K_120D, K_HARM, K_R77, K_HARM],
    [K_JSM, K_LRA, K_KH35, K_JSM],
    [K_120, K_120, K_120, K_120],
    [K_HARM, K_HARM, K_HARM, K_HARM],
    [K_120D, K_120D, K_R77, K_R77],
    [K_120D, K_120D, K_R77, K_R77],
    [K_LRA, K_SM6, K_YJ18, K_SM6],
    [K_SM6, K_NSM, K_YJ18, K_SM6],
    [K_NSM, K_SM6, K_KH35, K_SM6],
    [K_SM6, K_SM6, K_SM6, K_SM6],
    [K_MK48, K_KH35, K_MK48, K_KH35],
    [K_MK48, K_NSM, K_MK48, K_KH35],
];

/// Returns the deterministic 20-class capability and standoff profile (`D-027` / `D-035`).
pub const fn capability_profile(eq: AggregateEquipmentClass) -> ClassCapabilityProfile {
    use AggregateEquipmentClass as E;
    use TargetEngagementBand as B;
    const GA: u8 = MASK_GROUND | MASK_AIR_LOW;
    const GS: u8 = MASK_GROUND | MASK_SURFACE_MARITIME;
    const AA: u8 = MASK_AIR_LOW | MASK_AIR_HIGH;
    const FTR_M: u8 = MASK_AIR_HIGH | MASK_AIR_LOW | MASK_GROUND | MASK_SURFACE_MARITIME;
    const DDG_M: u8 = MASK_SURFACE_MARITIME | MASK_AIR_HIGH | MASK_AIR_LOW | MASK_GROUND;
    const FFG_M: u8 = MASK_SURFACE_MARITIME | MASK_AIR_HIGH | MASK_AIR_LOW;
    const SUB_M: u8 = MASK_SURFACE_MARITIME | MASK_SUBSURFACE;

    let (i, band, mask, br, sidc) = match eq {
        E::MainBattleTank => (0, B::Ground, GA, "Armor", "1000161211000000"),
        E::InfantryFightingVehicleApc => (1, B::Ground, GA, "Infantry", "1000181210000000"),
        E::MotorizedLightInfantry => (2, B::Ground, GA, "Infantry", "1000171205000000"),
        E::SelfPropelledArtillery => (3, B::Ground, GS, "Artillery", "1000161301000000"),
        E::MultipleLaunchRocketSystem => (4, B::Ground, GS, "Artillery", "1000181301000000"),
        E::ShortMediumRangeSam => (5, B::Ground, AA, "AirDefense", "1000161401000000"),
        E::LongRangeSam => (
            6,
            B::Ground,
            AA | MASK_SURFACE_MARITIME,
            "AirDefense",
            "1000161401000000",
        ),
        E::ConventionalTheaterMissileEw => (7, B::Ground, GS, "Artillery", "1000181301000000"),
        E::MultiroleFighter => (
            8,
            B::AirHighFixedWing,
            FTR_M,
            "AirForce",
            "0100151101000000",
        ),
        E::StrikeBomberConventional => (9, B::AirHighFixedWing, GS, "AirForce", "0100151102000000"),
        E::AttackHelicopter => (
            10,
            B::AirLowRotaryUcav,
            GA | MASK_SURFACE_MARITIME,
            "AirForce",
            "0100161106000000",
        ),
        E::ArmedUcavDroneWing => (11, B::AirLowRotaryUcav, GS, "AirForce", "0100151104000000"),
        E::AewAndIsrAircraft => (12, B::AirHighFixedWing, 0, "AirForce", "0100151105000000"),
        E::TankerTransportAircraft => (13, B::AirHighFixedWing, 0, "Logistics", "0100151108000000"),
        E::AircraftCarrier => (14, B::SurfaceMaritime, DDG_M, "Navy", "3000151201000000"),
        E::CruiserDestroyer => (15, B::SurfaceMaritime, DDG_M, "Navy", "3000151202000000"),
        E::FrigateCorvette => (16, B::SurfaceMaritime, FFG_M, "Navy", "3000151204000000"),
        E::AmphibiousSealiftShip => (
            17,
            B::SurfaceMaritime,
            MASK_AIR_LOW | MASK_SURFACE_MARITIME,
            "Navy",
            "3000151206000000",
        ),
        E::AttackSubmarineDiesel => (18, B::Subsurface, SUB_M, "Subsurface", "3500141101000000"),
        E::AttackSubmarineNuclearPowered => (
            19,
            B::Subsurface,
            SUB_M | MASK_GROUND,
            "Subsurface",
            "3500141101000000",
        ),
    };
    let n = NUM_TABLE[i];
    let s = SKU_TABLE[i];
    ClassCapabilityProfile {
        march_speed_mps: n[0] as f32,
        combat_speed_mps: n[1] as f32,
        surface_sensor_m: n[2] * 1_000.0,
        air_sensor_m: n[3] * 1_000.0,
        subsurface_sensor_m: n[4] * 1_000.0,
        min_range_m: n[5] * 1_000.0,
        effective_range_m: n[6] * 1_000.0,
        max_range_m: n[7] * 1_000.0,
        salvo_per_hull: n[8] as u32,
        reload_cooldown_s: n[9] as f32,
        default_alt_m: n[10],
        fuel_per_hull_kg: n[11] as f32,
        fuel_burn_kg_per_km_per_hull: n[12] as f32,
        rounds_per_hull: n[13] as u32,
        own_band: band,
        target_domain_mask: mask,
        primary_blue_sku: s[0],
        secondary_blue_sku: s[1],
        primary_red_sku: s[2],
        secondary_red_sku: s[3],
        branch_label: br,
        sidc_suffix: sidc,
    }
}
