//! Provenance-tracked static theater, unit, reserve, and weapon tables (`GW-T05a` `BP` separation).
//! Every pre-Phase-9 hand-seeded table entry is explicitly tagged `LEGACY_UNSOURCED` prior to `GW-T05b` calibration.

/// Provenance-tagged raw row pairing a catalog record with its audit status (`OBS-1` / `GW-T05a`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvenancedCatalogRow {
    pub provenance_status: &'static str,
    pub source_ref: &'static str,
    pub raw: &'static str,
}

const fn legacy(raw: &'static str) -> ProvenancedCatalogRow {
    ProvenancedCatalogRow {
        provenance_status: "LEGACY_UNSOURCED",
        source_ref: "D-014-SEED-UNVERIFIED",
        raw,
    }
}

const fn sourced_wpn(source_ref: &'static str, raw: &'static str) -> ProvenancedCatalogRow {
    ProvenancedCatalogRow {
        provenance_status: "OSINT_SOURCED",
        source_ref,
        raw,
    }
}

pub const PROVENANCED_THEATER_ROWS: &[ProvenancedCatalogRow] = &[
    legacy("suwalki_baltic|Baltic Sea & Suwalki Corridor|NATO Joint Task Force vs Eastern Combined Grouping (Air, Naval, Sub, Infantry, Armor, IADS)|54.68|20.85|7"),
    legacy("taiwan_strait|Taiwan Strait & Western Pacific|Carrier Air Wings, Destroyer SAGs, Submarines, Marine Littoral Infantry & Coastal Defense|24.35|120.45|7"),
    legacy("korean_peninsula|Korean Peninsula (38th Parallel)|High-Density Mechanized Infantry, Heavy Armor, Massed 155mm/MLRS Artillery, OCA & Aegis Navy|37.95|127.15|7"),
    legacy("eastern_med|Eastern Mediterranean & Aegean|Expeditionary Carrier Strike, FREMM ASW Frigates, Attack Subs, Marine Infantry & Coastal Fires|35.15|27.90|6"),
];

pub const PROVENANCED_BASE_ROWS: &[ProvenancedCatalogRow] = &[
    legacy("suwalki_baltic|Siauliai NATO AB|Airbase|1|55.894|23.395"),
    legacy("suwalki_baltic|Gdynia Naval Base|NavalBase|1|54.548|18.548"),
    legacy("suwalki_baltic|Suwalki Defense Hub|CommandHub|1|54.112|22.931"),
    legacy("suwalki_baltic|Chkalovsk Airbase|Airbase|2|54.766|20.397"),
    legacy("suwalki_baltic|Baltiysk Fleet Base|NavalBase|2|54.644|19.892"),
    legacy("taiwan_strait|Chiayi Airbase|Airbase|1|23.462|120.393"),
    legacy("taiwan_strait|Zuoying Naval Base|NavalBase|1|22.699|120.280"),
    legacy("taiwan_strait|Taipei Joint C2|CommandHub|1|25.048|121.532"),
    legacy("taiwan_strait|Longtian Airbase|Airbase|2|25.673|119.461"),
    legacy("taiwan_strait|Xiamen Naval Port|NavalBase|2|24.455|118.082"),
    legacy("korean_peninsula|Osan Joint Airbase|Airbase|1|37.091|127.030"),
    legacy("korean_peninsula|Pyeongtaek Fleet HQ|NavalBase|1|36.961|126.842"),
    legacy("korean_peninsula|Seoul Capital Defense|CommandHub|1|37.566|126.978"),
    legacy("korean_peninsula|Sunchon Airbase|Airbase|2|39.412|125.890"),
    legacy("korean_peninsula|Nampo Naval Base|NavalBase|2|38.727|125.407"),
    legacy("eastern_med|Souda Bay Air/Naval|NavalBase|1|35.531|24.149"),
    legacy("eastern_med|Akrotiri Airbase|Airbase|1|34.590|32.987"),
    legacy("eastern_med|Tartus Fleet Anchorage|NavalBase|2|34.912|35.874"),
    legacy("eastern_med|Latakia Airbase|Airbase|2|35.401|35.948"),
];

pub const PROVENANCED_UNIT_ROWS: &[ProvenancedCatalogRow] = &[
    legacy("suwalki_baltic|102|1|AirForce|31FW F-35A SQN|12x F-35A Lightning II|10030100151101000000|Air|Tac|55.72|23.18|9200|12|72|48000|295|235|SKU-AIM120D|SKU-AGM158B-JASSM"),
    legacy("suwalki_baltic|103|1|AirForce|52FW F-16CM SEAD|8x F-16CM Wild Weasel|10030100151102000000|Air|Tac|53.95|21.15|8400|8|48|32000|275|195|SKU-AGM88G-AARGM|SKU-AIM120D"),
    legacy("suwalki_baltic|104|1|AirForce|NATO E-3A AWACS|1x E-3A Sentry AEW&C|10030100141104000000|Air|Str|54.45|19.15|10200|1|0|62000|210|420|SKU-AIM120D|SKU-AIM120D"),
    legacy("suwalki_baltic|111|1|Navy|TF-65 BURKE DDG|3x Arleigh Burke DDG|10033000151202000000|MaritimeSurface|Opr|54.88|18.78|0|3|192|240000|15.5|270|SKU-RGM184-NSM|SKU-BGM109E-BLK5"),
    legacy("suwalki_baltic|112|1|Subsurface|HSWMS GOTLAND SSK|2x Gotland AIP Sub|10033500141101000000|Subsurface|Tac|55.38|19.35|-85|2|36|44000|11|110|SKU-MK48-ADCAP|SKU-RGM184-NSM"),
    legacy("suwalki_baltic|121|1|Infantry|2ND MECH INF BDE|58x M2A4 Bradley + Javelin|10031000181210000000|Land|Opr|54.05|22.78|142|58|1740|68000|14|42|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("suwalki_baltic|122|1|Infantry|173RD AIRBORNE REGT|36x Light Inf + ATGM/MANPADS|10031000171205000000|Land|Opr|54.52|23.34|118|36|980|24000|9.5|32|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("suwalki_baltic|101|1|Armor|1-66 ARMOR BN|44x M1A2 SEPv3 Abrams|10031000161211000000|Land|Opr|54.18|22.89|148|44|1760|54000|15|35|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("suwalki_baltic|123|1|Artillery|41ST HIMARS FAB|18x M142 HIMARS + M109A7|10031000161301000000|Land|Opr|53.92|22.45|136|18|432|36000|16|50|SKU-M31-GMLRS|SKU-PRSM-CONV"),
    legacy("suwalki_baltic|124|1|AirDefense|10TH PATRIOT BN|6x MIM-104F PAC-3 MSE|10031000161401000000|Land|Opr|54.28|21.95|125|6|192|25000|10|220|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("suwalki_baltic|125|1|Logistics|16TH SUSTAINMENT BDE|24x HEMTT Supply Convoy|10031000181601000000|Land|Opr|54.88|23.88|95|24|0|95000|18|25|SKU-155MM-EXCALIBUR|SKU-120MM-APFSDS"),
    legacy("suwalki_baltic|202|2|AirForce|27TH SU-35S REGT|12x Su-35S Flanker-E|10060100171101000000|Air|Tac|54.78|20.42|9100|12|72|49000|290|220|SKU-R77-1|SKU-KH35U-CONV"),
    legacy("suwalki_baltic|203|2|AirForce|4TH SU-34 STRIKE|8x Su-34 Fullback|10060100151102000000|Air|Tac|54.62|21.45|7600|8|56|38000|265|175|SKU-KH35U-CONV|SKU-R77-1"),
    legacy("suwalki_baltic|211|2|Navy|BALTIC CORVETTE DIV|4x Steregushchiy Corvette|10063000151202000000|MaritimeSurface|Opr|54.68|19.72|0|4|128|165000|15|210|SKU-KH35U-CONV|SKU-SM6-DUAL2"),
    legacy("suwalki_baltic|212|2|Subsurface|B-261 KILO SSK|2x Improved Kilo SSK (Conv)|10063500141101000000|Subsurface|Tac|55.18|19.55|-75|2|36|40000|10|95|SKU-MK48-ADCAP|SKU-KH35U-CONV"),
    legacy("suwalki_baltic|201|2|Infantry|2ND MOTOR RIFLE REGT|72x BMP-3 + Kornet Infantry|10061000171210000000|Land|Opr|54.58|22.18|68|72|2160|84000|13.5|38|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL"),
    legacy("suwalki_baltic|7001|2|Armor|11TH TANK VANGUARD|28x T-90M Breakthrough|10061000161211000000|Land|Tac|54.24|22.92|152|28|1120|38000|14.5|34|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL"),
    legacy("suwalki_baltic|223|2|Artillery|244TH ROCKET ARTY BDE|16x Tornado-S & 152mm|10061000181301000000|Land|Opr|54.48|21.82|74|16|384|36000|14|55|SKU-152MM-KRASNOPOL|SKU-PRSM-CONV"),
    legacy("suwalki_baltic|224|2|AirDefense|44TH S-400 SAM REGT|6x S-400 Conventional SAM|10061000171401000000|Land|Opr|54.71|20.62|58|6|192|26000|9.5|250|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("suwalki_baltic|301|3|Neutral|BALTIC SHIPPING LANE|6x Commercial Vessels|10043000181200000000|MaritimeSurface|Str|55.45|18.65|0|6|0|85000|9|40|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("taiwan_strait|102|1|AirForce|4TH TFW F-16V WING|16x F-16V Block 70|10030100171101000000|Air|Tac|23.48|120.42|8800|16|96|56000|285|210|SKU-AIM120D|SKU-LRASM-CONV"),
    legacy("taiwan_strait|103|1|AirForce|CVW-5 F-35C STRIKE|12x F-35C + EA-18G|10030100151101000000|Air|Tac|23.95|122.65|9600|12|72|52000|295|245|SKU-LRASM-CONV|SKU-AIM120D"),
    legacy("taiwan_strait|104|1|AirForce|VAW-125 E-2D HAWKEYE|2x E-2D + P-8A MPA|10030100141104000000|Air|Str|24.55|122.10|9500|2|16|48000|205|430|SKU-MK48-ADCAP|SKU-LRASM-CONV"),
    legacy("taiwan_strait|111|1|Navy|CSG-5 RONALD REAGAN|1x CVN + 4x Aegis DDG|10033000181202000000|MaritimeSurface|Opr|23.75|122.95|0|5|320|420000|15.5|310|SKU-SM6-DUAL2|SKU-BGM109E-BLK5"),
    legacy("taiwan_strait|112|1|Subsurface|SSN-784 NORTH DAKOTA|2x Virginia SSN (Conv)|10033500141101000000|Subsurface|Tac|22.85|119.55|-130|2|64|72000|13.5|120|SKU-MK48-ADCAP|SKU-BGM109E-BLK5"),
    legacy("taiwan_strait|121|1|Infantry|3RD MARINE LITTORAL REGT|42x Littoral Inf + NSM/Javelin|10031000171205000000|Land|Opr|23.56|119.58|35|42|1120|38000|11|95|SKU-RGM184-NSM|SKU-120MM-APFSDS"),
    legacy("taiwan_strait|122|1|Infantry|269TH MECH INF BDE|56x CM-34 Clouded Leopard|10031000181210000000|Land|Opr|24.92|121.22|85|56|1680|62000|15|40|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("taiwan_strait|101|1|Armor|584TH M1A2T ARMOR BDE|44x M1A2T Abrams|10031000181211000000|Land|Opr|24.78|120.98|70|44|1760|55000|14.5|35|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("taiwan_strait|123|1|Artillery|HAI FENG COASTAL & HIMARS|18x HF-III AShM + HIMARS|10031000161301000000|Land|Opr|24.18|120.55|95|18|360|34000|15|140|SKU-RGM184-NSM|SKU-M31-GMLRS"),
    legacy("taiwan_strait|124|1|AirDefense|SKY BOW III & PAC-3 BN|8x TK-3 / Patriot SAM|10031000161401000000|Land|Opr|25.05|121.48|120|8|256|28000|10|240|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("taiwan_strait|202|2|AirForce|9TH BDE J-20 STEALTH|12x J-20 Mighty Dragon|10060100171101000000|Air|Tac|25.68|119.42|9800|12|72|54000|300|240|SKU-R77-1|SKU-KH35U-CONV"),
    legacy("taiwan_strait|203|2|AirForce|J-16 MARITIME STRIKE|16x J-16 + KJ-500 AEW|10060100171102000000|Air|Tac|24.62|118.25|8600|16|96|62000|275|340|SKU-KH35U-CONV|SKU-R77-1"),
    legacy("taiwan_strait|211|2|Navy|TYPE-055 RENHAI SAG|2x Type-055 + 3x Type-052D|10063000181202000000|MaritimeSurface|Opr|24.85|119.85|0|5|360|340000|15.5|280|SKU-KH35U-CONV|SKU-SM6-DUAL2"),
    legacy("taiwan_strait|212|2|Subsurface|TYPE-039C YUAN SSK|3x Yuan AIP Sub (Conv)|10063500151101000000|Subsurface|Tac|23.35|119.05|-90|3|54|52000|10.5|100|SKU-MK48-ADCAP|SKU-KH35U-CONV"),
    legacy("taiwan_strait|201|2|Navy|TYPE-075 AMPHIB GROUP|3x LHD/LPD + Marine Bde|10063000181205000000|MaritimeSurface|Opr|24.38|118.68|0|6|180|280000|12.5|150|SKU-KH35U-CONV|SKU-120MM-APFSDS"),
    legacy("taiwan_strait|7001|2|Artillery|PHL-191 LONG-RANGE MLRS|18x 370mm Conventional MLRS|10061000181301000000|Land|Opr|25.38|119.12|65|18|432|42000|14|85|SKU-PRSM-CONV|SKU-152MM-KRASNOPOL"),
    legacy("taiwan_strait|224|2|AirDefense|HQ-9B COASTAL SAM REGT|8x HQ-9B Long-Range SAM|10061000171401000000|Land|Opr|24.95|118.65|80|8|256|28000|9.5|250|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("korean_peninsula|102|1|AirForce|17FW F-35A & KF-21|16x F-35A / KF-21 Boramae|10030100171101000000|Air|Tac|36.72|127.49|9100|16|96|58000|295|235|SKU-AIM120D|SKU-AGM158B-JASSM"),
    legacy("korean_peninsula|104|1|AirForce|E-737 PEACE EYE AEW|2x E-737 Airborne Radar|10030100141104000000|Air|Str|36.95|127.15|9800|2|0|54000|210|410|SKU-AIM120D|SKU-AIM120D"),
    legacy("korean_peninsula|111|1|Navy|TF-71 SEJONG AEGIS DDG|3x KDX-III Batch-II DDG|10033000151202000000|MaritimeSurface|Opr|37.15|125.85|0|3|240|250000|15.5|280|SKU-RGM184-NSM|SKU-BGM109E-BLK5"),
    legacy("korean_peninsula|112|1|Subsurface|KSS-III DOSAN SUB|2x KSS-III AIP Sub (Conv)|10033500141101000000|Subsurface|Tac|38.15|129.15|-95|2|48|52000|11.5|105|SKU-MK48-ADCAP|SKU-BGM109E-BLK5"),
    legacy("korean_peninsula|121|1|Infantry|CAPITAL MECH INF DIV|72x K21 IFV + Raybolt ATGM|10031000211210000000|Land|Opr|37.82|126.95|115|72|2160|82000|14.5|42|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("korean_peninsula|122|1|Infantry|2ND QUICK RESPONSE DIV|40x Air Assault Infantry|10031000211205000000|Land|Opr|37.45|127.55|165|40|1100|32000|11|34|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("korean_peninsula|101|1|Armor|VII CORPS K2 PANTHER|54x K2 Black Panther MBT|10031000181211000000|Land|Opr|37.88|127.28|140|54|2160|68000|15.5|38|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("korean_peninsula|123|1|Artillery|K9 THUNDER & CHUNMOO BDE|36x K9A1 155mm + K239 MLRS|10031000181301000000|Land|Opr|37.76|127.12|130|36|1080|54000|15|65|SKU-M31-GMLRS|SKU-155MM-EXCALIBUR"),
    legacy("korean_peninsula|124|1|AirDefense|L-SAM & PATRIOT PAC-3|8x L-SAM / PAC-3 Batteries|10031000161401000000|Land|Opr|37.52|127.02|95|8|256|28000|10|240|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("korean_peninsula|202|2|AirForce|1ST AIR DIV MIG-29|16x MiG-29 + Su-25|10060100171101000000|Air|Tac|39.25|125.88|8200|16|80|48000|265|165|SKU-R77-1|SKU-KH35U-CONV"),
    legacy("korean_peninsula|211|2|Navy|WEST SEA CORVETTE SQN|5x Amnok/Nampo Corvettes|10063000151202000000|MaritimeSurface|Opr|38.45|124.95|0|5|120|140000|14|155|SKU-KH35U-CONV|SKU-120MM-APFSDS"),
    legacy("korean_peninsula|212|2|Subsurface|EAST SEA SSK PACK|4x Coastal Attack Subs (Conv)|10063500151101000000|Subsurface|Tac|38.75|128.65|-70|4|48|38000|9.5|75|SKU-MK48-ADCAP|SKU-KH35U-CONV"),
    legacy("korean_peninsula|201|2|Infantry|II CORPS FORWARD INF DIV|88x Mechanized & Light Inf|10061000211210000000|Land|Opr|38.18|126.82|145|88|2640|86000|11.5|32|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("korean_peninsula|7001|2|Armor|105TH RYU KYONG-SU ARMOR|52x Heavy Tank Regiments|10061000211211000000|Land|Opr|38.28|127.18|160|52|1820|62000|13|30|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("korean_peninsula|223|2|Artillery|620TH 170MM & 240MM MRL|48x Long-Range Tube/Rocket|10061000211301000000|Land|Opr|38.22|126.98|155|48|1440|58000|11|55|SKU-155MM-EXCALIBUR|SKU-152MM-KRASNOPOL"),
    legacy("korean_peninsula|224|2|AirDefense|PONGAE-5 SAM BRIGADE|6x Long-Range Conventional SAM|10061000181401000000|Land|Opr|38.88|125.92|90|6|160|24000|9|210|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("eastern_med|102|1|AirForce|RAFALE-M & F-35B WING|14x Carrier Multi-Role Jets|10030100151101000000|Air|Tac|35.25|25.45|9000|14|84|52000|290|230|SKU-AIM120D|SKU-AGM158B-JASSM"),
    legacy("eastern_med|111|1|Navy|CTF-60 CARRIER & FREMM|1x CV + 4x FREMM/DDG|10033000181202000000|MaritimeSurface|Opr|34.95|25.85|0|5|280|380000|15.5|290|SKU-RGM184-NSM|SKU-BGM109E-BLK5"),
    legacy("eastern_med|112|1|Subsurface|ASTUTE / SUFFREN SSN|2x Fleet Attack Subs (Conv)|10033500141101000000|Subsurface|Tac|34.65|30.85|-120|2|56|68000|13.5|115|SKU-MK48-ADCAP|SKU-BGM109E-BLK5"),
    legacy("eastern_med|121|1|Infantry|26TH MARINE EXPED UNIT|38x Amphibious Inf + LAV/ATGM|10031000171205000000|Land|Opr|34.68|32.95|45|38|1140|42000|13|45|SKU-120MM-APFSDS|SKU-M31-GMLRS"),
    legacy("eastern_med|124|1|AirDefense|SAMP/T ASTER-30 BN|6x Aster-30 Air Defense|10031000161401000000|Land|Opr|35.32|25.15|85|6|180|24000|10|230|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("eastern_med|202|2|AirForce|LATAKIA FLANKER SQN|12x Multi-Role Strike Jets|10060100151101000000|Air|Tac|35.42|35.92|8600|12|72|46000|280|205|SKU-R77-1|SKU-KH35U-CONV"),
    legacy("eastern_med|211|2|Navy|MEDITERRANEAN SAG|4x Guided-Missile Frigates|10063000151202000000|MaritimeSurface|Opr|34.92|34.85|0|4|160|220000|15|235|SKU-KH35U-CONV|SKU-SM6-DUAL2"),
    legacy("eastern_med|212|2|Subsurface|EASTERN MED SSK PACK|2x Diesel-Electric Subs (Conv)|10063500141101000000|Subsurface|Tac|34.35|33.85|-85|2|36|40000|10|95|SKU-MK48-ADCAP|SKU-KH35U-CONV"),
    legacy("eastern_med|201|2|Infantry|COASTAL MECH INF BDE|54x Mechanized Infantry|10061000181210000000|Land|Opr|35.15|35.95|65|54|1620|62000|13.5|36|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL"),
    legacy("eastern_med|7001|2|Artillery|BASTION-P COASTAL ASHM|12x Coastal Anti-Ship Batteries|10061000161301000000|Land|Opr|35.02|35.90|55|12|144|32000|12|180|SKU-KH35U-CONV|SKU-152MM-KRASNOPOL"),
];

pub const PROVENANCED_LEGACY_ROWS: &[ProvenancedCatalogRow] = &[
    legacy("legacy|101|1|Armor|1-66 ARMOR BN|44x M1A2 Abrams|10031000161211000000|Land|Opr|54.18|22.89|148|44|1760|52000|15|45|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("legacy|102|1|AirForce|VIPER-21 OCA|4x F-16C Block 50|10030100151101000000|Air|Tac|54.34|22.61|7850|4|24|14000|280|210|SKU-AIM120D|SKU-AIM120D"),
    legacy("legacy|401|1|AirForce|SENTINEL-LEO ISR|1x Recon Sat|10030500251100000000|Space|Str|54.90|21.30|515000|1|0|420|7500|600|SKU-AIM120D|SKU-AIM120D"),
    legacy("legacy|7001|2|Armor|RED VANGUARD CO|14x T-90M Tank|10061000151211000000|Land|Tac|54.20|22.91|152|14|560|18500|14.5|40|SKU-152MM-KRASNOPOL|SKU-120MM-APFSDS"),
    legacy("legacy|201|2|Infantry|2ND MRR REGT|92x BMP-3 Infantry|10061000171210000000|Land|Opr|54.69|20.61|52|92|3600|110000|13.5|45|SKU-152MM-KRASNOPOL|SKU-120MM-APFSDS"),
    legacy("legacy|301|3|Neutral|BALTIC CORRIDOR|6x Merchant Ships|10043000181200000000|MaritimeSurface|Str|55.41|18.92|0|6|0|85000|9|40|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
];

pub const PROVENANCED_WEAPON_SPECS: &[ProvenancedCatalogRow] = &[
    sourced_wpn(
        "USAF AIM-120D Fact Sheet / CRS R46879",
        "SKU-AIM120D|AIM-120D AMRAAM BVR|AirToAir|160000|135000|180000|0.76|0.24|0.12|6",
    ),
    sourced_wpn(
        "DOD China Mil Power Report / CRS IF12645 BVR AAM",
        "SKU-R77-1|R-77-1 / PL-15 BVR AAM|AirToAir|150000|110000|200000|0.72|0.25|0.11|6",
    ),
    sourced_wpn(
        "USAF AGM-158B JASSM-ER Fact Sheet",
        "SKU-AGM158B-JASSM|AGM-158B JASSM-ER Cruise|AirStrike|460000|370000|925000|0.74|0.30|0.14|8",
    ),
    sourced_wpn(
        "USN NAVAIR AGM-88G AARGM-ER Program Brief",
        "SKU-AGM88G-AARGM|AGM-88G AARGM-ER SEAD|AirStrike|260000|200000|300000|0.78|0.22|0.16|6",
    ),
    sourced_wpn(
        "USN AGM-158C LRASM Program Summary",
        "SKU-LRASM-CONV|AGM-158C LRASM Anti-Ship|AntiShip|380000|320000|500000|0.75|0.28|0.15|6",
    ),
    sourced_wpn(
        "USN / USMC RGM-184A NSM Fact Sheet",
        "SKU-RGM184-NSM|RGM-184A Naval Strike Missile|AntiShip|220000|185000|250000|0.71|0.28|0.13|8",
    ),
    sourced_wpn(
        "USN BGM-109E Block V Maritime Strike Fact Sheet",
        "SKU-BGM109E-BLK5|Tomahawk Blk V Conventional|AntiShip|550000|460000|1600000|0.70|0.34|0.12|8",
    ),
    sourced_wpn(
        "ONI / CRS Anti-Ship Cruise Missile Compendium",
        "SKU-KH35U-CONV|Kh-35U / YJ-18 Conventional AShM|AntiShip|260000|220000|540000|0.68|0.32|0.13|8",
    ),
    sourced_wpn(
        "MDA / USN RIM-174 SM-6 & MIM-104F PAC-3 MSE Fact Sheet",
        "SKU-SM6-DUAL2|RIM-174 SM-6 / PAC-3 Interceptor|SamIntercept|240000|160000|370000|0.80|0.18|0.10|6",
    ),
    sourced_wpn(
        "USN Mk-48 ADCAP Heavyweight Torpedo Fact Sheet",
        "SKU-MK48-ADCAP|Mk-48 ADCAP / Heavy Torpedo|Torpedo|55000|38000|58000|0.82|0.12|0.18|4",
    ),
    sourced_wpn(
        "USA PEO Missiles & Space M31 GMLRS Fact Sheet",
        "SKU-M31-GMLRS|M31 GMLRS / Chunmoo 239mm|ArtilleryMlrs|92000|70000|150000|0.66|0.20|0.11|12",
    ),
    sourced_wpn(
        "CRS IF11991 Precision Strike Missile (PrSM) / SRBM Unitary",
        "SKU-PRSM-CONV|PrSM / Iskander-M Unitary HE|ArtilleryMlrs|380000|300000|499000|0.69|0.28|0.14|6",
    ),
    sourced_wpn(
        "USA M982 Excalibur / 155mm L52 Extended-Range Fact Sheet",
        "SKU-155MM-EXCALIBUR|155mm Excalibur / K9 HE|ArtilleryMlrs|45000|40000|54000|0.64|0.08|0.10|16",
    ),
    sourced_wpn(
        "USA M829A4 120mm APFSDS & FGM-148F Javelin Fact Sheet",
        "SKU-120MM-APFSDS|120mm APFSDS + Javelin ATGM|DirectFire|18000|4000|18500|0.72|0.10|0.09|16",
    ),
    sourced_wpn(
        "TRADOC ODIN 2K25 Krasnopol 152mm Laser-Guided Projectile (OBS-2 calibrated)",
        "SKU-152MM-KRASNOPOL|152mm Krasnopol / Kornet AT|ArtilleryMlrs|20000|18000|25000|0.62|0.22|0.08|12",
    ),
];

pub const PROVENANCED_RESERVE_SPECS: &[ProvenancedCatalogRow] = &[
    legacy("blue_af_f35|1|AirForce|RAPTOR-SQN|F-35A / F-22A Fighter Sqn (12x)|10030100151101000000|Air|9200|12|72|48000|295|230|SKU-AIM120D|SKU-AGM158B-JASSM"),
    legacy("blue_af_b1b|1|AirForce|LANCER-WING|B-1B Conventional Maritime Sqn (4x)|10030100151102000000|Air|10500|4|64|96000|265|210|SKU-LRASM-CONV|SKU-AGM158B-JASSM"),
    legacy("blue_navy_ddg|1|Navy|AEGIS-DDG|Arleigh Burke Flt III DDG Div (3x)|10033000151202000000|MaritimeSurface|0|3|180|240000|15.5|260|SKU-RGM184-NSM|SKU-BGM109E-BLK5"),
    legacy("blue_sub_ssn|1|Subsurface|SEAWOLF-SSN|Virginia SSN Attack Sub (2x Conv)|10033500141101000000|Subsurface|-110|2|56|65000|13|105|SKU-MK48-ADCAP|SKU-RGM184-NSM"),
    legacy("blue_inf_mech|1|Infantry|MECH-INF-BDE|Mechanized Infantry Bde (Bradley + Javelin)|10031000181210000000|Land|60|54|1620|68000|14|38|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("blue_inf_airborne|1|Infantry|AIRBORNE-REGT|Light / Airborne Infantry Regt (ATGM + Mortar)|10031000171205000000|Land|65|36|980|26000|9.5|28|SKU-120MM-APFSDS|SKU-155MM-EXCALIBUR"),
    legacy("blue_armor_bn|1|Armor|ABRAMS-BN|M1A2 SEPv3 Heavy Tank Bn (44x)|10031000161211000000|Land|70|44|1760|56000|15|32|SKU-120MM-APFSDS|SKU-120MM-APFSDS"),
    legacy("blue_arty_himars|1|Artillery|HIMARS-BN|M142 HIMARS / 155mm Fires Bn (18x)|10031000161301000000|Land|75|18|432|34000|16|45|SKU-M31-GMLRS|SKU-PRSM-CONV"),
    legacy("blue_sam_patriot|1|AirDefense|PATRIOT-BN|MIM-104F Patriot PAC-3 SAM Bn (6x)|10031000161401000000|Land|80|6|192|24000|10|210|SKU-SM6-DUAL2|SKU-SM6-DUAL2"),
    legacy("red_af_flanker|2|AirForce|FLANKER-REGT|Su-35S / J-20 Air Superiority Regt (12x)|10060100171101000000|Air|9400|12|72|50000|290|215|SKU-R77-1|SKU-KH35U-CONV"),
    legacy("red_navy_cruiser|2|Navy|SAG-CRUISER|Guided-Missile Surface Action Grp (4x)|10063000151202000000|MaritimeSurface|0|4|192|260000|15|240|SKU-KH35U-CONV|SKU-SM6-DUAL2"),
    legacy("red_sub_ssk|2|Subsurface|KILO-SSK|Conventional Attack Sub Pack (2x)|10063500141101000000|Subsurface|-95|2|36|42000|10.5|90|SKU-MK48-ADCAP|SKU-KH35U-CONV"),
    legacy("red_inf_mrr|2|Infantry|MOTOR-RIFLE|Motorized Infantry Regt (IFV + ATGM)|10061000171210000000|Land|60|64|1920|74000|13.5|34|SKU-120MM-APFSDS|SKU-152MM-KRASNOPOL"),
    legacy("red_arty_mlrs|2|Artillery|ROCKET-BDE|300mm MLRS & Conventional Strike Bde|10061000181301000000|Land|65|16|384|38000|14.5|50|SKU-152MM-KRASNOPOL|SKU-PRSM-CONV"),
];
