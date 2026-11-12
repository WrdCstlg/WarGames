//! Multi-theater Joint Force Order-of-Battle catalog (`D-014`).
//! Covers Air Force, Navy, Subsurface, Military Infantry, Armor, Artillery, Air Defense, and Logistics.

use crate::weapons_catalog::register_all_conventional_weapons;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use sim_core::{DeterministicWorldEcs, SimulationScaleTier, UnitEcsComponent, UnitInitSpec};
use sim_geodesy::Wgs84Coord;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategicBaseDto {
    pub name: String,
    pub kind: String,
    pub faction_id: u16,
    pub lat_deg: f64,
    pub lon_deg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TheaterDescriptorDto {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub center_lat: f64,
    pub center_lon: f64,
    pub default_zoom: u8,
    pub bases: Vec<StrategicBaseDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitDoctrineMeta {
    pub entity_id: u64,
    pub faction_id: u16,
    pub callsign: String,
    pub branch: String,
    pub platform: String,
    pub domain: String,
    pub max_speed_mps: f32,
    pub sensor_range_km: f64,
    pub primary_sku: String,
    pub secondary_sku: String,
    pub initial_hulls: u32,
}

const THEATER_ROWS: &[&str] = &[
    "suwalki_baltic|Baltic Sea & Suwalki Corridor|NATO Joint Task Force vs Eastern Combined Grouping (Air, Naval, Sub, Infantry, Armor, IADS)|54.68|20.85|7",
    "taiwan_strait|Taiwan Strait & Western Pacific|Carrier Air Wings, Destroyer SAGs, Submarines, Marine Littoral Infantry & Coastal Defense|24.35|120.45|7",
    "korean_peninsula|Korean Peninsula (38th Parallel)|High-Density Mechanized Infantry, Heavy Armor, Massed 155mm/MLRS Artillery, OCA & Aegis Navy|37.95|127.15|7",
    "eastern_med|Eastern Mediterranean & Aegean|Expeditionary Carrier Strike, FREMM ASW Frigates, Attack Subs, Marine Infantry & Coastal Fires|35.15|27.90|6",
];

const BASE_ROWS: &[&str] = &[
    "suwalki_baltic|Siauliai NATO AB|Airbase|1|55.894|23.395",
    "suwalki_baltic|Gdynia Naval Base|NavalBase|1|54.548|18.548",
    "suwalki_baltic|Suwalki Defense Hub|CommandHub|1|54.112|22.931",
    "suwalki_baltic|Chkalovsk Airbase|Airbase|2|54.766|20.397",
    "suwalki_baltic|Baltiysk Fleet Base|NavalBase|2|54.644|19.892",
    "taiwan_strait|Chiayi Airbase|Airbase|1|23.462|120.393",
    "taiwan_strait|Zuoying Naval Base|NavalBase|1|22.699|120.280",
    "taiwan_strait|Taipei Joint C2|CommandHub|1|25.048|121.532",
    "taiwan_strait|Longtian Airbase|Airbase|2|25.673|119.461",
    "taiwan_strait|Xiamen Naval Port|NavalBase|2|24.455|118.082",
    "korean_peninsula|Osan Joint Airbase|Airbase|1|37.091|127.030",
    "korean_peninsula|Pyeongtaek Fleet HQ|NavalBase|1|36.961|126.842",
    "korean_peninsula|Seoul Capital Defense|CommandHub|1|37.566|126.978",
    "korean_peninsula|Sunchon Airbase|Airbase|2|39.412|125.890",
    "korean_peninsula|Nampo Naval Base|NavalBase|2|38.727|125.407",
    "eastern_med|Souda Bay Air/Naval|NavalBase|1|35.531|24.149",
    "eastern_med|Akrotiri Airbase|Airbase|1|34.590|32.987",
    "eastern_med|Tartus Fleet Anchorage|NavalBase|2|34.912|35.874",
    "eastern_med|Latakia Airbase|Airbase|2|35.401|35.948",
];

const UNIT_ROWS: &[&str] = &[
    "suwalki_baltic|102|1|AirForce|31FW F-35A SQN|12x F-35A Lightning II|10030100151101000000|Air|Tac|55.72|23.18|9200|12|72|48000|295|235|SKU-AIM120D|SKU-AGM158B-JASSM",
    "suwalki_baltic|103|1|AirForce|52FW F-16CM SEAD|8x F-16CM Wild Weasel|10030100151102000000|Air|Tac|53.95|21.15|8400|8|48|32000|275|195|SKU-AGM88G-AARGM|SKU-AIM120D",
    "suwalki_baltic|104|1|AirForce|NATO E-3A AWACS|1x E-3A Sentry AEW&C|10030100141104000000|Air|Str|54.45|19.15|10200|1|0|62000|210|420|SKU-AIM120D|SKU-AIM120D",
    "suwalki_baltic|111|1|Navy|TF-65 BURKE DDG|3x Arleigh Burke DDG|10033000151202000000|MaritimeSurface|Opr|54.88|18.78|0|3|192|240000|15.5|270|SKU-RGM184-NSM|SKU-BGM109E-BLK5",
    "suwalki_baltic|112|1|Subsurface|HSWMS GOTLAND SSK|2x Gotland AIP Sub|10033500141101000000|Subsurface|Tac|55.38|19.35|-85|2|36|44000|11|110|SKU-MK48-ADCAP|SKU-RGM184-NSM",
    "suwalki_baltic|121|1|Infantry|2ND MECH INF BDE|58x M2A4 Bradley + Javelin|10031000181210000000|Land|Opr|54.05|22.78|142|58|1740|68000|14|42|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "suwalki_baltic|122|1|Infantry|173RD AIRBORNE REGT|36x Light Inf + ATGM/MANPADS|10031000171205000000|Land|Opr|54.52|23.34|118|36|980|24000|9.5|32|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "suwalki_baltic|101|1|Armor|1-66 ARMOR BN|44x M1A2 SEPv3 Abrams|10031000161211000000|Land|Opr|54.18|22.89|148|44|1760|54000|15|35|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "suwalki_baltic|123|1|Artillery|41ST HIMARS FAB|18x M142 HIMARS + M109A7|10031000161301000000|Land|Opr|53.92|22.45|136|18|432|36000|16|50|SKU-M31-GMLRS|SKU-PRSM-CONV",
    "suwalki_baltic|124|1|AirDefense|10TH PATRIOT BN|6x MIM-104F PAC-3 MSE|10031000161401000000|Land|Opr|54.28|21.95|125|6|192|25000|10|220|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "suwalki_baltic|125|1|Logistics|16TH SUSTAINMENT BDE|24x HEMTT Supply Convoy|10031000181601000000|Land|Opr|54.88|23.88|95|24|0|95000|18|25|SKU-155MM-EXCALIBUR|SKU-120MM-APFSDS",
    "suwalki_baltic|202|2|AirForce|27TH SU-35S REGT|12x Su-35S Flanker-E|10060100171101000000|Air|Tac|54.78|20.42|9100|12|72|49000|290|220|SKU-R77-1|SKU-KH35U-CONV",
    "suwalki_baltic|203|2|AirForce|4TH SU-34 STRIKE|8x Su-34 Fullback|10060100151102000000|Air|Tac|54.62|21.45|7600|8|56|38000|265|175|SKU-KH35U-CONV|SKU-R77-1",
    "suwalki_baltic|211|2|Navy|BALTIC CORVETTE DIV|4x Steregushchiy Corvette|10063000151202000000|MaritimeSurface|Opr|54.68|19.72|0|4|128|165000|15|210|SKU-KH35U-CONV|SKU-SM6-DUAL2",
    "suwalki_baltic|212|2|Subsurface|B-261 KILO SSK|2x Improved Kilo SSK (Conv)|10063500141101000000|Subsurface|Tac|55.18|19.55|-75|2|36|40000|10|95|SKU-MK48-ADCAP|SKU-KH35U-CONV",
    "suwalki_baltic|201|2|Infantry|2ND MOTOR RIFLE REGT|72x BMP-3 + Kornet Infantry|10061000171210000000|Land|Opr|54.58|22.18|68|72|2160|84000|13.5|38|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL",
    "suwalki_baltic|7001|2|Armor|11TH TANK VANGUARD|28x T-90M Breakthrough|10061000161211000000|Land|Tac|54.24|22.92|152|28|1120|38000|14.5|34|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL",
    "suwalki_baltic|223|2|Artillery|244TH ROCKET ARTY BDE|16x Tornado-S & 152mm|10061000181301000000|Land|Opr|54.48|21.82|74|16|384|36000|14|55|SKU-152MM-KRASNOPOL|SKU-PRSM-CONV",
    "suwalki_baltic|224|2|AirDefense|44TH S-400 SAM REGT|6x S-400 Conventional SAM|10061000171401000000|Land|Opr|54.71|20.62|58|6|192|26000|9.5|250|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "suwalki_baltic|301|3|Neutral|BALTIC SHIPPING LANE|6x Commercial Vessels|10043000181200000000|MaritimeSurface|Str|55.45|18.65|0|6|0|85000|9|40|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "taiwan_strait|102|1|AirForce|4TH TFW F-16V WING|16x F-16V Block 70|10030100171101000000|Air|Tac|23.48|120.42|8800|16|96|56000|285|210|SKU-AIM120D|SKU-LRASM-CONV",
    "taiwan_strait|103|1|AirForce|CVW-5 F-35C STRIKE|12x F-35C + EA-18G|10030100151101000000|Air|Tac|23.95|122.65|9600|12|72|52000|295|245|SKU-LRASM-CONV|SKU-AIM120D",
    "taiwan_strait|104|1|AirForce|VAW-125 E-2D HAWKEYE|2x E-2D + P-8A MPA|10030100141104000000|Air|Str|24.55|122.10|9500|2|16|48000|205|430|SKU-MK48-ADCAP|SKU-LRASM-CONV",
    "taiwan_strait|111|1|Navy|CSG-5 RONALD REAGAN|1x CVN + 4x Aegis DDG|10033000181202000000|MaritimeSurface|Opr|23.75|122.95|0|5|320|420000|15.5|310|SKU-SM6-DUAL2|SKU-BGM109E-BLK5",
    "taiwan_strait|112|1|Subsurface|SSN-784 NORTH DAKOTA|2x Virginia SSN (Conv)|10033500141101000000|Subsurface|Tac|22.85|119.55|-130|2|64|72000|13.5|120|SKU-MK48-ADCAP|SKU-BGM109E-BLK5",
    "taiwan_strait|121|1|Infantry|3RD MARINE LITTORAL REGT|42x Littoral Inf + NSM/Javelin|10031000171205000000|Land|Opr|23.56|119.58|35|42|1120|38000|11|95|SKU-RGM184-NSM|SKU-120MM-APFSDS",
    "taiwan_strait|122|1|Infantry|269TH MECH INF BDE|56x CM-34 Clouded Leopard|10031000181210000000|Land|Opr|24.92|121.22|85|56|1680|62000|15|40|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "taiwan_strait|101|1|Armor|584TH M1A2T ARMOR BDE|44x M1A2T Abrams|10031000181211000000|Land|Opr|24.78|120.98|70|44|1760|55000|14.5|35|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "taiwan_strait|123|1|Artillery|HAI FENG COASTAL & HIMARS|18x HF-III AShM + HIMARS|10031000161301000000|Land|Opr|24.18|120.55|95|18|360|34000|15|140|SKU-RGM184-NSM|SKU-M31-GMLRS",
    "taiwan_strait|124|1|AirDefense|SKY BOW III & PAC-3 BN|8x TK-3 / Patriot SAM|10031000161401000000|Land|Opr|25.05|121.48|120|8|256|28000|10|240|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "taiwan_strait|202|2|AirForce|9TH BDE J-20 STEALTH|12x J-20 Mighty Dragon|10060100171101000000|Air|Tac|25.68|119.42|9800|12|72|54000|300|240|SKU-R77-1|SKU-KH35U-CONV",
    "taiwan_strait|203|2|AirForce|J-16 MARITIME STRIKE|16x J-16 + KJ-500 AEW|10060100171102000000|Air|Tac|24.62|118.25|8600|16|96|62000|275|340|SKU-KH35U-CONV|SKU-R77-1",
    "taiwan_strait|211|2|Navy|TYPE-055 RENHAI SAG|2x Type-055 + 3x Type-052D|10063000181202000000|MaritimeSurface|Opr|24.85|119.85|0|5|360|340000|15.5|280|SKU-KH35U-CONV|SKU-SM6-DUAL2",
    "taiwan_strait|212|2|Subsurface|TYPE-039C YUAN SSK|3x Yuan AIP Sub (Conv)|10063500151101000000|Subsurface|Tac|23.35|119.05|-90|3|54|52000|10.5|100|SKU-MK48-ADCAP|SKU-KH35U-CONV",
    "taiwan_strait|201|2|Navy|TYPE-075 AMPHIB GROUP|3x LHD/LPD + Marine Bde|10063000181205000000|MaritimeSurface|Opr|24.38|118.68|0|6|180|280000|12.5|150|SKU-KH35U-CONV|SKU-120MM-APFSDS",
    "taiwan_strait|7001|2|Artillery|PHL-191 LONG-RANGE MLRS|18x 370mm Conventional MLRS|10061000181301000000|Land|Opr|25.38|119.12|65|18|432|42000|14|85|SKU-PRSM-CONV|SKU-152MM-KRASNOPOL",
    "taiwan_strait|224|2|AirDefense|HQ-9B COASTAL SAM REGT|8x HQ-9B Long-Range SAM|10061000171401000000|Land|Opr|24.95|118.65|80|8|256|28000|9.5|250|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "korean_peninsula|102|1|AirForce|17FW F-35A & KF-21|16x F-35A / KF-21 Boramae|10030100171101000000|Air|Tac|36.72|127.49|9100|16|96|58000|295|235|SKU-AIM120D|SKU-AGM158B-JASSM",
    "korean_peninsula|104|1|AirForce|E-737 PEACE EYE AEW|2x E-737 Airborne Radar|10030100141104000000|Air|Str|36.95|127.15|9800|2|0|54000|210|410|SKU-AIM120D|SKU-AIM120D",
    "korean_peninsula|111|1|Navy|TF-71 SEJONG AEGIS DDG|3x KDX-III Batch-II DDG|10033000151202000000|MaritimeSurface|Opr|37.15|125.85|0|3|240|250000|15.5|280|SKU-RGM184-NSM|SKU-BGM109E-BLK5",
    "korean_peninsula|112|1|Subsurface|KSS-III DOSAN SUB|2x KSS-III AIP Sub (Conv)|10033500141101000000|Subsurface|Tac|38.15|129.15|-95|2|48|52000|11.5|105|SKU-MK48-ADCAP|SKU-BGM109E-BLK5",
    "korean_peninsula|121|1|Infantry|CAPITAL MECH INF DIV|72x K21 IFV + Raybolt ATGM|10031000211210000000|Land|Opr|37.82|126.95|115|72|2160|82000|14.5|42|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "korean_peninsula|122|1|Infantry|2ND QUICK RESPONSE DIV|40x Air Assault Infantry|10031000211205000000|Land|Opr|37.45|127.55|165|40|1100|32000|11|34|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "korean_peninsula|101|1|Armor|VII CORPS K2 PANTHER|54x K2 Black Panther MBT|10031000181211000000|Land|Opr|37.88|127.28|140|54|2160|68000|15.5|38|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "korean_peninsula|123|1|Artillery|K9 THUNDER & CHUNMOO BDE|36x K9A1 155mm + K239 MLRS|10031000181301000000|Land|Opr|37.76|127.12|130|36|1080|54000|15|65|SKU-M31-GMLRS|SKU-155MM-EXCALIBUR",
    "korean_peninsula|124|1|AirDefense|L-SAM & PATRIOT PAC-3|8x L-SAM / PAC-3 Batteries|10031000161401000000|Land|Opr|37.52|127.02|95|8|256|28000|10|240|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "korean_peninsula|202|2|AirForce|1ST AIR DIV MIG-29|16x MiG-29 + Su-25|10060100171101000000|Air|Tac|39.25|125.88|8200|16|80|48000|265|165|SKU-R77-1|SKU-KH35U-CONV",
    "korean_peninsula|211|2|Navy|WEST SEA CORVETTE SQN|5x Amnok/Nampo Corvettes|10063000151202000000|MaritimeSurface|Opr|38.45|124.95|0|5|120|140000|14|155|SKU-KH35U-CONV|SKU-120MM-APFSDS",
    "korean_peninsula|212|2|Subsurface|EAST SEA SSK PACK|4x Coastal Attack Subs (Conv)|10063500151101000000|Subsurface|Tac|38.75|128.65|-70|4|48|38000|9.5|75|SKU-MK48-ADCAP|SKU-KH35U-CONV",
    "korean_peninsula|201|2|Infantry|II CORPS FORWARD INF DIV|88x Mechanized & Light Inf|10061000211210000000|Land|Opr|38.18|126.82|145|88|2640|86000|11.5|32|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR",
    "korean_peninsula|7001|2|Armor|105TH RYU KYONG-SU ARMOR|52x Heavy Tank Regiments|10061000211211000000|Land|Opr|38.28|127.18|160|52|1820|62000|13|30|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "korean_peninsula|223|2|Artillery|620TH 170MM & 240MM MRL|48x Long-Range Tube/Rocket|10061000211301000000|Land|Opr|38.22|126.98|155|48|1440|58000|11|55|SKU-155MM-EXCALIBUR|SKU-152MM-KRASNOPOL",
    "korean_peninsula|224|2|AirDefense|PONGAE-5 SAM BRIGADE|6x Long-Range Conventional SAM|10061000181401000000|Land|Opr|38.88|125.92|90|6|160|24000|9|210|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "eastern_med|102|1|AirForce|RAFALE-M & F-35B WING|14x Carrier Multi-Role Jets|10030100151101000000|Air|Tac|35.25|25.45|9000|14|84|52000|290|230|SKU-AIM120D|SKU-AGM158B-JASSM",
    "eastern_med|111|1|Navy|CTF-60 CARRIER & FREMM|1x CV + 4x FREMM/DDG|10033000181202000000|MaritimeSurface|Opr|34.95|25.85|0|5|280|380000|15.5|290|SKU-RGM184-NSM|SKU-BGM109E-BLK5",
    "eastern_med|112|1|Subsurface|ASTUTE / SUFFREN SSN|2x Fleet Attack Subs (Conv)|10033500141101000000|Subsurface|Tac|34.65|30.85|-120|2|56|68000|13.5|115|SKU-MK48-ADCAP|SKU-BGM109E-BLK5",
    "eastern_med|121|1|Infantry|26TH MARINE EXPED UNIT|38x Amphibious Inf + LAV/ATGM|10031000171205000000|Land|Opr|34.68|32.95|45|38|1140|42000|13|45|SKU-120MM-APFSDS|SKU-M31-GMLRS",
    "eastern_med|124|1|AirDefense|SAMP/T ASTER-30 BN|6x Aster-30 Air Defense|10031000161401000000|Land|Opr|35.32|25.15|85|6|180|24000|10|230|SKU-SM6-DUAL2|SKU-SM6-DUAL2",
    "eastern_med|202|2|AirForce|LATAKIA FLANKER SQN|12x Multi-Role Strike Jets|10060100151101000000|Air|Tac|35.42|35.92|8600|12|72|46000|280|205|SKU-R77-1|SKU-KH35U-CONV",
    "eastern_med|211|2|Navy|MEDITERRANEAN SAG|4x Guided-Missile Frigates|10063000151202000000|MaritimeSurface|Opr|34.92|34.85|0|4|160|220000|15|235|SKU-KH35U-CONV|SKU-SM6-DUAL2",
    "eastern_med|212|2|Subsurface|EASTERN MED SSK PACK|2x Diesel-Electric Subs (Conv)|10063500141101000000|Subsurface|Tac|34.35|33.85|-85|2|36|40000|10|95|SKU-MK48-ADCAP|SKU-KH35U-CONV",
    "eastern_med|201|2|Infantry|COASTAL MECH INF BDE|54x Mechanized Infantry|10061000181210000000|Land|Opr|35.15|35.95|65|54|1620|62000|13.5|36|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL",
    "eastern_med|7001|2|Artillery|BASTION-P COASTAL ASHM|12x Coastal Anti-Ship Batteries|10061000161301000000|Land|Opr|35.02|35.90|55|12|144|32000|12|180|SKU-KH35U-CONV|SKU-152MM-KRASNOPOL",
];

const LEGACY_ROWS: &[&str] = &[
    "legacy|101|1|Armor|1-66 ARMOR BN|44x M1A2 Abrams|10031000161211000000|Land|Opr|54.18|22.89|148|44|1760|52000|15|45|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
    "legacy|102|1|AirForce|VIPER-21 OCA|4x F-16C Block 50|10030100151101000000|Air|Tac|54.34|22.61|7850|4|24|14000|280|210|SKU-AIM120D|SKU-AIM120D",
    "legacy|401|1|AirForce|SENTINEL-LEO ISR|1x Recon Sat|10030500251100000000|Space|Str|54.90|21.30|515000|1|0|420|7500|600|SKU-AIM120D|SKU-AIM120D",
    "legacy|7001|2|Armor|RED VANGUARD CO|14x T-90M Tank|10061000151211000000|Land|Tac|54.20|22.91|152|14|560|18500|14.5|40|SKU-152MM-KRASNOPOL|SKU-120MM-APFSDS",
    "legacy|201|2|Infantry|2ND MRR REGT|92x BMP-3 Infantry|10061000171210000000|Land|Opr|54.69|20.61|52|92|3600|110000|13.5|45|SKU-152MM-KRASNOPOL|SKU-120MM-APFSDS",
    "legacy|301|3|Neutral|BALTIC CORRIDOR|6x Merchant Ships|10043000181200000000|MaritimeSurface|Str|55.41|18.92|0|6|0|85000|9|40|SKU-120MM-APFSDS|SKU-120MM-APFSDS",
];

fn parse_unit_meta(p: &[&str]) -> UnitDoctrineMeta {
    UnitDoctrineMeta {
        entity_id: p[1].parse().expect("id"),
        faction_id: p[2].parse().expect("fac"),
        branch: p[3].to_string(),
        callsign: p[4].to_string(),
        platform: p[5].to_string(),
        domain: p[7].to_string(),
        max_speed_mps: p[15].parse().expect("speed"),
        sensor_range_km: p[16].parse().expect("sensor"),
        primary_sku: p[17].to_string(),
        secondary_sku: p[18].to_string(),
        initial_hulls: p[12].parse().expect("hulls"),
    }
}

/// Lists all 4 playable Joint Multi-Domain theaters.
pub fn list_theaters() -> Vec<TheaterDescriptorDto> {
    THEATER_ROWS
        .iter()
        .map(|row| {
            let p: Vec<&str> = row.split('|').collect();
            let tid = p[0];
            let bases = BASE_ROWS
                .iter()
                .filter_map(|b| {
                    let bp: Vec<&str> = b.split('|').collect();
                    (bp[0] == tid).then(|| StrategicBaseDto {
                        name: bp[1].to_string(),
                        kind: bp[2].to_string(),
                        faction_id: bp[3].parse().expect("fac"),
                        lat_deg: bp[4].parse().expect("lat"),
                        lon_deg: bp[5].parse().expect("lon"),
                    })
                })
                .collect();
            TheaterDescriptorDto {
                id: tid.to_string(),
                name: p[1].to_string(),
                subtitle: p[2].to_string(),
                center_lat: p[3].parse().expect("clat"),
                center_lon: p[4].parse().expect("clon"),
                default_zoom: p[5].parse().expect("zoom"),
                bases,
            }
        })
        .collect()
}

/// Builds a full Joint Multi-Domain Conventional scenario for `theater_id`.
pub fn build_joint_theater(
    theater_id: &str,
) -> Option<(
    TheaterDescriptorDto,
    DeterministicWorldEcs,
    IndexMap<u64, UnitDoctrineMeta>,
)> {
    let desc = list_theaters().into_iter().find(|t| t.id == theater_id)?;
    let mut world =
        DeterministicWorldEcs::new(format!("polemos-{theater_id}"), 0x504F_4C4D_2026_0014);
    register_all_conventional_weapons(&mut world);
    let mut m = IndexMap::new();
    for row in UNIT_ROWS {
        let p: Vec<&str> = row.split('|').collect();
        if p[0] != theater_id {
            continue;
        }
        let meta = parse_unit_meta(&p);
        let tier = match p[8] {
            "Tac" => SimulationScaleTier::Tactical,
            "Str" => SimulationScaleTier::Strategic,
            _ => SimulationScaleTier::Operational,
        };
        let pos = Wgs84Coord::new(
            p[9].parse().expect("lat"),
            p[10].parse().expect("lon"),
            p[11].parse().expect("alt"),
        )
        .expect("valid theater WGS-84 coordinate");
        let burn = match meta.domain.as_str() {
            "Air" => 4.2,
            "Land" => 2.8,
            _ => 9.5,
        };
        world.register_unit(
            UnitEcsComponent::new(UnitInitSpec {
                entity_id: meta.entity_id,
                faction_id: meta.faction_id,
                sidc_2525e: p[6].to_string(),
                position: pos,
                readiness_pct: 0.96,
                cohesion_pct: 0.94,
                fuel_kg: p[14].parse().expect("fuel"),
                hull_count: meta.initial_hulls,
                munition_rounds: p[13].parse().expect("rounds"),
            })
            .with_scale_tier(tier)
            .with_fuel_burn_rate(burn),
        );
        m.insert(meta.entity_id, meta);
    }
    Some((desc, world, m))
}

/// Metadata matching the 6-unit legacy `GatewayAppState::default()` seed.
pub fn build_legacy_seed_meta() -> (TheaterDescriptorDto, IndexMap<u64, UnitDoctrineMeta>) {
    let desc = list_theaters().into_iter().next().expect("suwalki");
    let mut m = IndexMap::new();
    for row in LEGACY_ROWS {
        let p: Vec<&str> = row.split('|').collect();
        let meta = parse_unit_meta(&p);
        m.insert(meta.entity_id, meta);
    }
    (desc, m)
}
