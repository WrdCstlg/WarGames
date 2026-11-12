//! Conventional-only weapons catalog and deployable joint-force reserve templates (`D-014`).
//! Zero nuclear, biological, chemical, or radiological (WMD) weapons exist in this catalog.

use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, SalvoWeaponProfile};

/// Metadata describing an authentic conventional munition profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConventionalWeaponDto {
    pub sku: String,
    pub name: String,
    pub category: String,
    pub max_range_m: f64,
    pub base_pk: f32,
    pub defender_intercept_pk: f32,
    pub defender_intercepts_per_hull: u32,
    pub suppression_per_leaker: f32,
    pub default_salvo: u32,
    pub warhead_class: String,
}

/// Pre-validated conventional unit template available for theater reinforcement (`POST /api/v1/deploy`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReserveUnitTemplateDto {
    pub template_id: String,
    pub faction_id: u16,
    pub branch: String,
    pub callsign_prefix: String,
    pub platform: String,
    pub sidc_2525e: String,
    pub domain: String,
    pub default_alt_m: f64,
    pub hull_count: u32,
    pub munition_rounds: u32,
    pub fuel_kg: f32,
    pub max_speed_mps: f32,
    pub sensor_range_km: f64,
    pub primary_sku: String,
    pub secondary_sku: String,
}

const WEAPON_SPECS: &[&str] = &[
    "SKU-AIM120D|AIM-120D AMRAAM BVR|AirToAir|160000|0.76|0.24|0.12|6",
    "SKU-R77-1|R-77-1 / PL-15 BVR AAM|AirToAir|150000|0.72|0.25|0.11|6",
    "SKU-AGM158B-JASSM|AGM-158B JASSM-ER Cruise|AirStrike|460000|0.74|0.30|0.14|8",
    "SKU-AGM88G-AARGM|AGM-88G AARGM-ER SEAD|AirStrike|260000|0.78|0.22|0.16|6",
    "SKU-LRASM-CONV|AGM-158C LRASM Anti-Ship|AntiShip|380000|0.75|0.28|0.15|6",
    "SKU-RGM184-NSM|RGM-184A Naval Strike Missile|AntiShip|220000|0.71|0.28|0.13|8",
    "SKU-BGM109E-BLK5|Tomahawk Blk V Conventional|AntiShip|550000|0.70|0.34|0.12|8",
    "SKU-KH35U-CONV|Kh-35U / YJ-18 Conventional AShM|AntiShip|260000|0.68|0.32|0.13|8",
    "SKU-SM6-DUAL2|RIM-174 SM-6 / PAC-3 Interceptor|SamIntercept|240000|0.80|0.18|0.10|6",
    "SKU-MK48-ADCAP|Mk-48 ADCAP / Heavy Torpedo|Torpedo|55000|0.82|0.12|0.18|4",
    "SKU-M31-GMLRS|M31 GMLRS / Chunmoo 239mm|ArtilleryMlrs|92000|0.66|0.20|0.11|12",
    "SKU-PRSM-CONV|PrSM / Iskander-M Unitary HE|ArtilleryMlrs|380000|0.69|0.28|0.14|6",
    "SKU-155MM-EXCALIBUR|155mm Excalibur / K9 HE|ArtilleryMlrs|45000|0.64|0.08|0.10|16",
    "SKU-120MM-APFSDS|120mm APFSDS + Javelin ATGM|DirectFire|18000|0.72|0.10|0.09|16",
    "SKU-152MM-KRASNOPOL|152mm Krasnopol / Kornet AT|ArtilleryMlrs|260000|0.62|0.22|0.08|12",
];

const RESERVE_SPECS: &[&str] = &[
    "blue_af_f35|1|AirForce|RAPTOR-SQN|F-35A / F-22A Fighter Sqn (12x)|10030100151101000000|Air|9200|12|72|48000|295|230|SKU-AIM120D|SKU-AGM158B-JASSM",
    "blue_af_b1b|1|AirForce|LANCER-WING|B-1B Conventional Maritime Sqn (4x)|10030100151102000000|Air|10500|4|64|96000|265|210|SKU-LRASM-CONV|SKU-AGM158B-JASSM",
    "blue_navy_ddg|1|Navy|AEGIS-DDG|Arleigh Burke Flt III DDG Div (3x)|10033000151202000000|MaritimeSurface|0|3|180|240000|15.5|260|SKU-RGM184-NSM|SKU-BGM109E-BLK5",
    "blue_sub_ssn|1|Subsurface|SEAWOLF-SSN|Virginia SSN Attack Sub (2x Conv)|10033500141101000000|Subsurface|-110|2|56|65000|13|105|SKU-MK48-ADCAP|SKU-RGM184-NSM",
    "blue_inf_mech|1|Infantry|MECH-INF-BDE|Mechanized Infantry Bde (Bradley + Javelin)|10031000181210000000|Land|60|54|1620|68000|14|38|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "blue_inf_airborne|1|Infantry|AIRBORNE-REGT|Light / Airborne Infantry Regt (ATGM + Mortar)|10031000171205000000|Land|65|36|980|26000|9.5|28|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "blue_armor_bn|1|Armor|ABRAMS-BN|M1A2 SEPv3 Heavy Tank Bn (44x)|10031000161211000000|Land|70|44|1760|56000|15|32|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "blue_arty_himars|1|Artillery|HIMARS-BN|M142 HIMARS / 155mm Fires Bn (18x)|10031000161301000000|Land|75|18|432|34000|16|45|SKU-M31-GMLRS|SKU-PRSM-CONV",
    "blue_sam_patriot|1|AirDefense|PATRIOT-BN|MIM-104F Patriot PAC-3 SAM Bn (6x)|10031000161401000000|Land|80|6|192|24000|10|210|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "red_af_flanker|2|AirForce|FLANKER-REGT|Su-35S / J-20 Air Superiority Regt (12x)|10060100171101000000|Air|9400|12|72|50000|290|215|SKU-R77-1|SKU-KH35U-CONV",
    "red_navy_cruiser|2|Navy|SAG-CRUISER|Guided-Missile Surface Action Grp (4x)|10063000151202000000|MaritimeSurface|0|4|192|260000|15|240|SKU-KH35U-CONV|SKU-SM6-DUAL2",
    "red_sub_ssk|2|Subsurface|KILO-SSK|Conventional Attack Sub Pack (2x)|10063500141101000000|Subsurface|-95|2|36|42000|10.5|90|SKU-MK48-ADCAP|SKU-KH35U-CONV",
    "red_inf_mrr|2|Infantry|MOTOR-RIFLE|Motorized Infantry Regt (IFV + ATGM)|10061000171210000000|Land|60|64|1920|74000|13.5|34|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL",
    "red_arty_mlrs|2|Artillery|ROCKET-BDE|300mm MLRS & Conventional Strike Bde|10061000181301000000|Land|65|16|384|38000|14.5|50|SKU-152MM-KRASNOPOL|SKU-PRSM-CONV",
];

fn parse_weapon_row(row: &str) -> ConventionalWeaponDto {
    let p: Vec<&str> = row.split('|').collect();
    ConventionalWeaponDto {
        sku: p[0].to_string(),
        name: p[1].to_string(),
        category: p[2].to_string(),
        max_range_m: p[3].parse().expect("valid range"),
        base_pk: p[4].parse().expect("valid pk"),
        defender_intercept_pk: p[5].parse().expect("valid ipk"),
        defender_intercepts_per_hull: 1,
        suppression_per_leaker: p[6].parse().expect("valid sup"),
        default_salvo: p[7].parse().expect("valid salvo"),
        warhead_class: "Conventional HE / Kinetic".to_string(),
    }
}

fn parse_reserve_row(row: &str) -> ReserveUnitTemplateDto {
    let p: Vec<&str> = row.split('|').collect();
    ReserveUnitTemplateDto {
        template_id: p[0].to_string(),
        faction_id: p[1].parse().expect("valid faction"),
        branch: p[2].to_string(),
        callsign_prefix: p[3].to_string(),
        platform: p[4].to_string(),
        sidc_2525e: p[5].to_string(),
        domain: p[6].to_string(),
        default_alt_m: p[7].parse().expect("valid alt"),
        hull_count: p[8].parse().expect("valid hulls"),
        munition_rounds: p[9].parse().expect("valid rounds"),
        fuel_kg: p[10].parse().expect("valid fuel"),
        max_speed_mps: p[11].parse().expect("valid speed"),
        sensor_range_km: p[12].parse().expect("valid sensor"),
        primary_sku: p[13].to_string(),
        secondary_sku: p[14].to_string(),
    }
}

/// Returns the complete catalog of strictly conventional weapon profiles (`0` WMD).
pub fn conventional_weapons_catalog() -> Vec<ConventionalWeaponDto> {
    WEAPON_SPECS.iter().map(|r| parse_weapon_row(r)).collect()
}

/// Registers every conventional weapon profile onto `world`.
pub fn register_all_conventional_weapons(world: &mut DeterministicWorldEcs) {
    for spec in conventional_weapons_catalog() {
        world.register_weapon_profile(SalvoWeaponProfile {
            munition_sku_id: spec.sku,
            max_range_m: spec.max_range_m,
            base_pk: spec.base_pk,
            defender_intercept_pk: spec.defender_intercept_pk,
            defender_intercepts_per_hull: spec.defender_intercepts_per_hull,
            suppression_per_leaker: spec.suppression_per_leaker,
        });
    }
}

/// Returns pre-validated Air Force, Navy, Submarine, Infantry, Armor, Artillery, and SAM reserves.
pub fn reserve_unit_templates() -> Vec<ReserveUnitTemplateDto> {
    RESERVE_SPECS.iter().map(|r| parse_reserve_row(r)).collect()
}
