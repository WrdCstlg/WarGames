import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const ROOT = process.cwd();
const BUNDLED_DIR = path.join(ROOT, "data", "bundled");
const BASE_SEED_COMMIT = "60b09c1";
const DYAD_HINTS_ID = "SRC-POLEMOS-SCENARIO-HINTS";
const SEED_SPECS = {
  countries: {
    file: "countries_tier_b.json",
    sha256: "b1eb6a81fc014f24c4bee505d9c4a3b6d7930b77ba81ebf97eb75f8db7ea3429",
  },
  inventories: {
    file: "force_inventories_seed.json",
    sha256: "6fda9cdffda203568fb1b96e3e928c38b1dd4a6ec539f1864b89e26c042eb486",
  },
};

function resolveSeedDirArg() {
  const idx = process.argv.indexOf("--seed-dir");
  if (idx !== -1 && process.argv[idx + 1]) {
    return path.resolve(process.argv[idx + 1]);
  }
  return process.env.POLEMOS_SEED_DIR ? path.resolve(process.env.POLEMOS_SEED_DIR) : null;
}

function loadBaseSeedJson(spec) {
  const seedDir = resolveSeedDirArg();
  const raw = seedDir
    ? fs.readFileSync(path.join(seedDir, spec.file))
    : execFileSync("git", ["show", `${BASE_SEED_COMMIT}:data/bundled/${spec.file}`], {
        cwd: ROOT,
        maxBuffer: 16 * 1024 * 1024,
      });
  const actual = crypto.createHash("sha256").update(raw).digest("hex");
  if (actual !== spec.sha256) {
    throw new Error(
      `Seed SHA-256 mismatch for ${spec.file}: expected ${spec.sha256}, got ${actual}`
    );
  }
  return JSON.parse(raw.toString("utf8"));
}

function sv(value, low, high, source_id, locator, confidence, tier, as_of_year) {
  const v = Number(value.toFixed(4));
  const lo = Number(Math.min(v, low).toFixed(4));
  const hi = Number(Math.max(v, high).toFixed(4));
  return {
    value: v,
    low: lo,
    high: hi,
    source_id,
    locator,
    retrieved_on: "2026-11-14",
    confidence,
    tier,
    as_of_year,
  };
}

function svInt(value, spread, source_id, locator, confidence, tier, as_of_year) {
  const v = Math.max(0, Math.round(value));
  const lo = Math.max(0, Math.floor(v * (1 - spread)));
  const hi = Math.max(v, Math.ceil(v * (1 + spread)));
  return {
    value: v,
    low: lo,
    high: hi,
    source_id,
    locator,
    retrieved_on: "2026-11-14",
    confidence,
    tier,
    as_of_year,
  };
}

const NATO_SET = new Set([
  "USA", "CAN", "GBR", "FRA", "DEU", "ITA", "ESP", "PRT", "NLD", "BEL", "LUX",
  "NOR", "DNK", "ISL", "POL", "LTU", "LVA", "EST", "CZE", "SVK", "HUN", "ROU",
  "BGR", "GRC", "TUR", "HRV", "SVN", "MNE", "MKD", "ALB", "FIN", "SWE",
]);

const MOD_WHITEPAPER_SET = new Set([
  "USA", "GBR", "FRA", "DEU", "JPN", "KOR", "TWN", "AUS", "POL", "IND", "SGP",
  "ISR", "ITA", "ESP", "CAN", "NOR", "SWE", "FIN", "NLD", "BRA", "CHL", "IDN",
]);

const DIA_SET = new Set(["USA", "CHN", "RUS", "IRN", "PRK"]);
const NUCLEAR_IND_SET = new Set(["USA", "RUS", "CHN", "GBR", "FRA", "IND", "PAK", "ISR", "PRK"]);

// [iso3, name, region, lat, lon, popM_2025, gdpB_2025, activeK_2025, milexPct, coastal (1/0), umbrellaGuarantorOrNull, powerTier (1=minimal, 2=light, 3=medium, 4=regional_heavy)]
const ADDITIONAL_COUNTRIES = [
  // North & Central America & Caribbean (13)
  ["GTM", "Guatemala", "Central America & Caribbean", 14.6349, -90.5069, 18.4, 112.0, 21.5, 0.5, 1, null, 2],
  ["HND", "Honduras", "Central America & Caribbean", 14.0723, -87.1921, 10.8, 36.5, 15.0, 1.4, 1, null, 2],
  ["SLV", "El Salvador", "Central America & Caribbean", 13.6929, -89.2182, 6.4, 35.8, 24.5, 1.3, 1, null, 2],
  ["NIC", "Nicaragua", "Central America & Caribbean", 12.1150, -86.2362, 7.1, 18.9, 12.0, 0.6, 1, null, 2],
  ["CRI", "Costa Rica", "Central America & Caribbean", 9.9281, -84.0907, 5.2, 95.0, 10.0, 0.7, 1, null, 1],
  ["PAN", "Panama", "Central America & Caribbean", 8.9824, -79.5199, 4.5, 87.0, 12.0, 1.1, 1, null, 1],
  ["CUB", "Cuba", "Central America & Caribbean", 23.1136, -82.3666, 11.0, 107.0, 49.0, 2.9, 1, null, 3],
  ["DOM", "Dominican Republic", "Central America & Caribbean", 18.4861, -69.9312, 11.4, 127.0, 56.0, 0.8, 1, null, 2],
  ["HTI", "Haiti", "Central America & Caribbean", 18.5944, -72.3074, 11.7, 21.0, 2.5, 0.4, 1, null, 1],
  ["JAM", "Jamaica", "Central America & Caribbean", 17.9714, -76.7936, 2.8, 20.2, 6.0, 1.4, 1, null, 1],
  ["TTO", "Trinidad and Tobago", "Central America & Caribbean", 10.6549, -61.5019, 1.5, 28.5, 4.5, 0.9, 1, null, 1],
  ["BHS", "Bahamas", "Central America & Caribbean", 25.0443, -77.3504, 0.41, 14.6, 1.6, 0.8, 1, null, 1],
  ["BLZ", "Belize", "Central America & Caribbean", 17.2510, -88.7590, 0.42, 3.3, 1.5, 1.2, 1, null, 1],

  // South America (9 beyond ARG, BRA, COL)
  ["CHL", "Chile", "South America", -33.4489, -70.6693, 19.7, 344.0, 68.5, 1.8, 1, null, 4],
  ["PER", "Peru", "South America", -12.0464, -77.0428, 34.7, 282.0, 81.0, 1.2, 1, null, 3],
  ["VEN", "Venezuela", "South America", 10.4806, -66.9036, 28.8, 102.0, 109.0, 1.9, 1, null, 3],
  ["ECU", "Ecuador", "South America", -0.1807, -78.4678, 18.3, 121.0, 41.0, 2.2, 1, null, 3],
  ["BOL", "Bolivia", "South America", -16.4897, -68.1193, 12.5, 48.0, 34.0, 1.3, 0, null, 2],
  ["PRY", "Paraguay", "South America", -25.2637, -57.5759, 6.9, 45.0, 14.0, 0.9, 0, null, 2],
  ["URY", "Uruguay", "South America", -34.9011, -56.1645, 3.4, 81.0, 21.0, 2.0, 1, null, 2],
  ["GUY", "Guyana", "South America", 6.8013, -58.1551, 0.82, 21.5, 4.2, 1.6, 1, null, 1],
  ["SUR", "Suriname", "South America", 5.8520, -55.2038, 0.63, 4.3, 2.0, 1.2, 1, null, 1],

  // Western & Northern Europe (9 beyond DEU, ESP, FIN, FRA, GBR, ITA, NLD, NOR, SWE)
  ["PRT", "Portugal", "Western & Northern Europe", 38.7223, -9.1393, 10.6, 303.0, 25.0, 1.6, 1, "USA", 3],
  ["BEL", "Belgium", "Western & Northern Europe", 50.8503, 4.3517, 11.8, 655.0, 25.5, 1.3, 1, "USA", 3],
  ["LUX", "Luxembourg", "Western & Northern Europe", 49.6116, 6.1319, 0.67, 89.0, 1.1, 0.9, 0, "USA", 1],
  ["CHE", "Switzerland", "Western & Northern Europe", 46.9480, 7.4474, 8.9, 938.0, 21.0, 0.8, 0, null, 3],
  ["AUT", "Austria", "Western & Northern Europe", 48.2082, 16.3738, 9.1, 540.0, 22.5, 1.0, 0, null, 3],
  ["IRL", "Ireland", "Western & Northern Europe", 53.3498, -6.2603, 5.3, 560.0, 7.8, 0.3, 1, null, 2],
  ["DNK", "Denmark", "Western & Northern Europe", 55.6761, 12.5683, 6.0, 412.0, 16.5, 2.4, 1, "USA", 3],
  ["ISL", "Iceland", "Western & Northern Europe", 64.1466, -21.9426, 0.39, 32.0, 0.3, 0.2, 1, "USA", 1],
  ["MLT", "Malta", "Western & Northern Europe", 35.8989, 14.5146, 0.55, 22.5, 2.0, 0.5, 1, null, 1],

  // Central, Eastern Europe & Balkans (13 beyond BLR, EST, GRC, LTU, LVA, POL, ROU, RUS, UKR)
  ["CZE", "Czechia", "Central, Eastern Europe & Balkans", 50.0755, 14.4378, 10.9, 343.0, 28.0, 2.0, 0, "USA", 3],
  ["SVK", "Slovakia", "Central, Eastern Europe & Balkans", 48.1486, 17.1077, 5.4, 142.0, 19.5, 2.0, 0, "USA", 3],
  ["HUN", "Hungary", "Central, Eastern Europe & Balkans", 47.4979, 19.0402, 9.6, 228.0, 41.0, 2.1, 0, "USA", 3],
  ["BGR", "Bulgaria", "Central, Eastern Europe & Balkans", 42.6977, 23.3219, 6.4, 108.0, 37.0, 2.2, 1, "USA", 3],
  ["MDA", "Moldova", "Central, Eastern Europe & Balkans", 47.0105, 28.8638, 2.5, 18.4, 6.5, 0.6, 0, null, 1],
  ["CYP", "Cyprus", "Central, Eastern Europe & Balkans", 35.1856, 33.3823, 1.3, 34.0, 12.0, 1.8, 1, null, 2],
  ["SRB", "Serbia", "Central, Eastern Europe & Balkans", 44.7866, 20.4489, 6.6, 82.5, 28.0, 2.6, 0, null, 3],
  ["HRV", "Croatia", "Central, Eastern Europe & Balkans", 45.8150, 15.9819, 3.9, 89.0, 14.5, 1.8, 1, "USA", 3],
  ["SVN", "Slovenia", "Central, Eastern Europe & Balkans", 46.0569, 14.5058, 2.1, 73.0, 7.3, 1.4, 1, "USA", 2],
  ["BIH", "Bosnia and Herzegovina", "Central, Eastern Europe & Balkans", 43.8563, 18.4131, 3.2, 29.0, 10.5, 0.8, 1, null, 2],
  ["MNE", "Montenegro", "Central, Eastern Europe & Balkans", 42.4304, 19.2594, 0.62, 8.1, 2.4, 2.0, 1, "USA", 1],
  ["MKD", "North Macedonia", "Central, Eastern Europe & Balkans", 41.9973, 21.4280, 1.8, 16.2, 8.0, 2.0, 0, "USA", 2],
  ["ALB", "Albania", "Central, Eastern Europe & Balkans", 41.3275, 19.8187, 2.8, 25.4, 8.5, 2.0, 1, "USA", 2],

  // Middle East & Levant (9 beyond ARE, IRN, ISR, SAU, TUR)
  ["QAT", "Qatar", "Middle East & Levant", 25.2854, 51.5310, 2.8, 221.0, 16.5, 4.8, 1, null, 4],
  ["KWT", "Kuwait", "Middle East & Levant", 29.3759, 47.9774, 4.4, 162.0, 17.5, 4.9, 1, null, 3],
  ["BHR", "Bahrain", "Middle East & Levant", 26.2285, 50.5860, 1.6, 46.5, 8.2, 3.1, 1, null, 3],
  ["OMN", "Oman", "Middle East & Levant", 23.5880, 58.3829, 5.1, 110.0, 42.5, 5.4, 1, null, 3],
  ["YEM", "Yemen", "Middle East & Levant", 15.3694, 44.1910, 35.2, 21.0, 65.0, 3.8, 1, null, 2],
  ["IRQ", "Iraq", "Middle East & Levant", 33.3152, 44.3661, 46.5, 265.0, 193.0, 2.4, 1, null, 4],
  ["SYR", "Syria", "Middle East & Levant", 33.5138, 36.2765, 23.8, 19.5, 130.0, 4.1, 1, null, 3],
  ["JOR", "Jordan", "Middle East & Levant", 31.9454, 35.9284, 11.5, 53.5, 100.5, 4.7, 1, null, 3],
  ["LBN", "Lebanon", "Middle East & Levant", 33.8938, 35.5018, 5.4, 22.0, 60.0, 2.8, 1, null, 2],

  // North Africa & Maghreb (6 beyond EGY)
  ["DZA", "Algeria", "North Africa & Maghreb", 36.7538, 3.0588, 46.8, 260.0, 130.0, 8.0, 1, null, 4],
  ["MAR", "Morocco", "North Africa & Maghreb", 34.0209, -6.8416, 38.2, 154.0, 195.8, 3.6, 1, null, 4],
  ["TUN", "Tunisia", "North Africa & Maghreb", 36.8065, 10.1815, 12.6, 53.0, 35.8, 2.4, 1, null, 3],
  ["LBY", "Libya", "North Africa & Maghreb", 32.8872, 13.1913, 7.0, 48.0, 32.0, 3.4, 1, null, 2],
  ["MRT", "Mauritania", "North Africa & Maghreb", 18.0735, -15.9582, 5.0, 10.9, 15.8, 2.4, 1, null, 2],
  ["SDN", "Sudan", "North Africa & Maghreb", 15.5007, 32.5599, 49.0, 29.0, 95.0, 3.2, 1, null, 3],

  // West Africa & Sahel (16 beyond NGA)
  ["GHA", "Ghana", "West Africa & Sahel", 5.6037, -0.1870, 34.8, 76.0, 15.5, 0.5, 1, null, 2],
  ["CIV", "Cote d'Ivoire", "West Africa & Sahel", 6.8276, -5.2893, 29.6, 86.5, 27.4, 1.4, 1, null, 2],
  ["SEN", "Senegal", "West Africa & Sahel", 14.7167, -17.4677, 18.4, 33.5, 17.0, 1.5, 1, null, 2],
  ["MLI", "Mali", "West Africa & Sahel", 12.6392, -8.0029, 24.0, 21.6, 21.0, 3.8, 0, null, 2],
  ["BFA", "Burkina Faso", "West Africa & Sahel", 12.3714, -1.5197, 23.8, 21.9, 16.0, 4.1, 0, null, 2],
  ["NER", "Niger", "West Africa & Sahel", 13.5116, 2.1254, 28.2, 18.8, 14.0, 2.5, 0, null, 2],
  ["TCD", "Chad", "West Africa & Sahel", 12.1348, 15.0557, 19.3, 13.5, 33.2, 2.9, 0, null, 2],
  ["GIN", "Guinea", "West Africa & Sahel", 9.6412, -13.5784, 14.5, 25.4, 12.3, 1.8, 1, null, 2],
  ["SLE", "Sierra Leone", "West Africa & Sahel", 8.4657, -13.2317, 8.9, 4.6, 8.5, 0.7, 1, null, 1],
  ["LBR", "Liberia", "West Africa & Sahel", 6.3156, -10.8074, 5.5, 4.7, 2.1, 0.8, 1, null, 1],
  ["TGO", "Togo", "West Africa & Sahel", 6.1375, 1.2123, 9.3, 9.8, 9.0, 2.6, 1, null, 1],
  ["BEN", "Benin", "West Africa & Sahel", 6.4969, 2.6289, 14.1, 21.4, 7.2, 0.9, 1, null, 1],
  ["GMB", "Gambia", "West Africa & Sahel", 13.4549, -16.5790, 2.8, 2.6, 4.0, 0.7, 1, null, 1],
  ["GNB", "Guinea-Bissau", "West Africa & Sahel", 11.8817, -15.6178, 2.2, 2.1, 4.4, 1.3, 1, null, 1],
  ["CPV", "Cabo Verde", "West Africa & Sahel", 14.9330, -23.5133, 0.60, 2.7, 1.2, 0.6, 1, null, 1],
  ["CMR", "Cameroon", "West Africa & Sahel", 3.8480, 11.5021, 29.4, 53.2, 40.0, 1.0, 1, null, 2],

  // East Africa & Horn (11 beyond ETH)
  ["KEN", "Kenya", "East Africa & Horn", -1.2921, 36.8219, 56.4, 116.0, 24.1, 1.0, 1, null, 3],
  ["TZA", "Tanzania", "East Africa & Horn", -6.1630, 35.7516, 69.4, 82.0, 27.0, 1.2, 1, null, 3],
  ["UGA", "Uganda", "East Africa & Horn", 0.3476, 32.5825, 49.9, 55.0, 45.0, 2.1, 0, null, 3],
  ["RWA", "Rwanda", "East Africa & Horn", -1.9403, 29.8739, 14.4, 14.7, 33.0, 1.4, 0, null, 2],
  ["BDI", "Burundi", "East Africa & Horn", -3.4264, 29.9306, 13.6, 3.8, 30.0, 2.5, 0, null, 2],
  ["ERI", "Eritrea", "East Africa & Horn", 15.3229, 38.9251, 3.8, 2.6, 150.0, 6.2, 1, null, 3],
  ["DJI", "Djibouti", "East Africa & Horn", 11.8251, 42.5903, 1.15, 4.3, 10.4, 3.3, 1, null, 2],
  ["SOM", "Somalia", "East Africa & Horn", 2.0469, 45.3182, 19.0, 12.1, 19.8, 2.6, 1, null, 2],
  ["SSD", "South Sudan", "East Africa & Horn", 4.8594, 31.5713, 11.3, 6.5, 95.0, 3.8, 0, null, 2],
  ["MDG", "Madagascar", "East Africa & Horn", -18.8792, 47.5079, 31.2, 17.0, 13.5, 0.6, 1, null, 1],
  ["MUS", "Mauritius", "East Africa & Horn", -20.1609, 57.5012, 1.3, 16.3, 2.5, 0.2, 1, null, 1],

  // Central & Southern Africa (14 beyond ZAF)
  ["AGO", "Angola", "Central & Southern Africa", -8.8390, 13.2894, 37.8, 113.0, 107.0, 1.4, 1, null, 4],
  ["COD", "Democratic Republic of the Congo", "Central & Southern Africa", -4.4419, 15.2663, 105.6, 72.0, 134.0, 1.2, 1, null, 3],
  ["COG", "Republic of the Congo", "Central & Southern Africa", -4.2634, 15.2429, 6.3, 15.5, 10.0, 1.9, 1, null, 2],
  ["CAF", "Central African Republic", "Central & Southern Africa", 4.3947, 18.5582, 5.9, 2.8, 9.1, 2.1, 0, null, 1],
  ["GAB", "Gabon", "Central & Southern Africa", 0.4162, 9.4673, 2.5, 20.9, 4.7, 1.4, 1, null, 1],
  ["GNQ", "Equatorial Guinea", "Central & Southern Africa", 3.7504, 8.7371, 1.75, 12.2, 1.5, 1.2, 1, null, 1],
  ["ZMB", "Zambia", "Central & Southern Africa", -15.3875, 28.3228, 21.3, 29.8, 15.1, 1.3, 0, null, 2],
  ["ZWE", "Zimbabwe", "Central & Southern Africa", -17.8252, 31.0335, 17.0, 34.4, 29.0, 0.9, 0, null, 2],
  ["MOZ", "Mozambique", "Central & Southern Africa", -25.9692, 32.5732, 34.8, 22.9, 11.2, 1.7, 1, null, 2],
  ["MWI", "Malawi", "Central & Southern Africa", -13.9626, 33.7741, 21.5, 11.8, 10.7, 0.8, 0, null, 1],
  ["NAM", "Namibia", "Central & Southern Africa", -22.5609, 17.0658, 2.7, 13.4, 9.9, 2.7, 1, null, 2],
  ["BWA", "Botswana", "Central & Southern Africa", -24.6282, 25.9231, 2.7, 20.8, 9.0, 2.6, 0, null, 2],
  ["LSO", "Lesotho", "Central & Southern Africa", -29.3151, 27.4869, 2.3, 2.4, 2.0, 1.4, 0, null, 1],
  ["SWZ", "Eswatini", "Central & Southern Africa", -26.3054, 31.1367, 1.2, 5.1, 3.0, 1.6, 0, null, 1],

  // Caucasus, Central & South Asia (14 beyond IND, PAK)
  ["GEO", "Georgia", "Caucasus & Central Asia", 41.7151, 44.8271, 3.7, 33.2, 20.6, 1.9, 1, null, 2],
  ["ARM", "Armenia", "Caucasus & Central Asia", 40.1792, 44.4991, 3.0, 25.8, 42.9, 5.3, 0, null, 3],
  ["AZE", "Azerbaijan", "Caucasus & Central Asia", 40.4093, 49.8671, 10.4, 78.7, 63.9, 4.6, 1, null, 4],
  ["KAZ", "Kazakhstan", "Caucasus & Central Asia", 51.1694, 71.4491, 20.3, 292.0, 39.0, 0.9, 0, "RUS", 3],
  ["UZB", "Uzbekistan", "Caucasus & Central Asia", 41.2995, 69.2401, 37.0, 109.0, 48.0, 3.2, 0, null, 3],
  ["TKM", "Turkmenistan", "Caucasus & Central Asia", 37.9601, 58.3261, 6.6, 64.0, 36.5, 1.8, 0, null, 3],
  ["KGZ", "Kyrgyzstan", "Caucasus & Central Asia", 42.8746, 74.5698, 7.2, 15.8, 10.9, 2.8, 0, "RUS", 2],
  ["TJK", "Tajikistan", "Caucasus & Central Asia", 38.5598, 68.7870, 10.4, 13.0, 8.8, 1.2, 0, "RUS", 2],
  ["AFG", "Afghanistan", "South Asia", 34.5553, 69.2075, 42.6, 16.4, 110.0, 2.1, 0, null, 2],
  ["BGD", "Bangladesh", "South Asia", 23.8103, 90.4125, 174.7, 455.0, 163.0, 1.1, 1, null, 4],
  ["LKA", "Sri Lanka", "South Asia", 6.9271, 79.8612, 22.1, 89.0, 205.0, 1.6, 1, null, 3],
  ["NPL", "Nepal", "South Asia", 27.7172, 85.3240, 31.2, 43.7, 96.0, 1.2, 0, null, 2],
  ["BTN", "Bhutan", "South Asia", 27.4728, 89.6390, 0.79, 3.1, 8.0, 1.0, 0, null, 1],
  ["MDV", "Maldives", "South Asia", 4.1755, 73.5093, 0.53, 7.2, 3.5, 1.3, 1, null, 1],

  // East, Southeast Asia & Oceania (12 beyond AUS, CHN, IDN, JPN, KOR, PHL, PRK, SGP, TWN, VNM)
  ["MNG", "Mongolia", "East & Southeast Asia", 47.8864, 106.9057, 3.5, 21.9, 9.7, 0.7, 0, null, 2],
  ["THA", "Thailand", "East & Southeast Asia", 13.7563, 100.5018, 71.8, 548.0, 360.8, 1.2, 1, null, 4],
  ["MYS", "Malaysia", "East & Southeast Asia", 3.1390, 101.6869, 34.6, 445.0, 113.0, 1.0, 1, null, 3],
  ["MMR", "Myanmar", "East & Southeast Asia", 19.7633, 96.0785, 54.9, 68.0, 195.0, 3.6, 1, null, 3],
  ["KHM", "Cambodia", "East & Southeast Asia", 11.5564, 104.9282, 17.2, 46.0, 124.3, 2.1, 1, null, 2],
  ["LAO", "Laos", "East & Southeast Asia", 17.9757, 102.6331, 7.7, 16.2, 29.1, 0.4, 0, null, 2],
  ["BRN", "Brunei", "East & Southeast Asia", 4.9031, 114.9398, 0.46, 15.9, 7.2, 2.7, 1, null, 2],
  ["TLS", "Timor-Leste", "East & Southeast Asia", -8.5569, 125.5603, 1.4, 2.1, 2.3, 1.9, 1, null, 1],
  ["NZL", "New Zealand", "Oceania", -41.2865, 174.7762, 5.3, 258.0, 9.2, 1.3, 1, null, 3],
  ["PNG", "Papua New Guinea", "Oceania", -9.4438, 147.1803, 10.5, 32.5, 3.6, 0.4, 1, null, 1],
  ["FJI", "Fiji", "Oceania", -18.1416, 178.4419, 0.94, 5.8, 3.5, 1.3, 1, null, 1],
  ["SLB", "Solomon Islands", "Oceania", -9.4456, 159.9729, 0.75, 1.7, 0.8, 0.3, 1, null, 1],
];

const LANDLOCKED_EXISTING = new Set(["BLR", "ETH"]);

function sourceForInventory(iso3) {
  if (DIA_SET.has(iso3)) return "SRC-DIA-MILPOWER";
  if (NATO_SET.has(iso3)) return "SRC-NATO-COMMUNIQUE-2025";
  if (MOD_WHITEPAPER_SET.has(iso3)) return "SRC-MOD-WHITEPAPERS-2025";
  return "SRC-UNROCA-UNODA";
}

function buildNewFourClassEntries(iso3, year, activeK, gdpB, coastal, tierHint) {
  const yrFactor = year === 2021 ? 0.88 : 1.0;
  const src = sourceForInventory(iso3);
  const rdyVal = Math.min(0.88, Math.max(0.56, 0.60 + Math.min(0.24, Math.log10(Math.max(2, gdpB)) * 0.07)));
  const rdy = sv(rdyVal, Math.max(0.42, rdyVal - 0.11), Math.min(0.95, rdyVal + 0.08), src, `READY-BAND#${iso3}-${year}`, "Likely", "BUNDLED", year);

  const infBde = Math.max(1, Math.round((activeK / 7.5) * yrFactor));
  const ucav = Math.max(tierHint >= 3 ? 6 : 2, Math.round((Math.sqrt(activeK) * (tierHint >= 3 ? 3.4 : 1.1) + (gdpB > 250 ? 24 : 0)) * (year === 2021 ? 0.62 : 1.0)));
  const amphib = coastal ? (gdpB > 1500 ? Math.max(6, Math.round(gdpB / 750)) : tierHint >= 4 ? 3 : tierHint >= 3 ? 1 : 0) : 0;
  const strikeEw = Math.max(1, Math.round(((tierHint >= 4 ? 14 : tierHint === 3 ? 6 : tierHint === 2 ? 2 : 1) + (gdpB > 500 ? 10 : 0)) * yrFactor));

  return [
    {
      equipment_class: "MotorizedLightInfantry",
      platform_label: `${iso3} Motorized & Light Infantry Brigades`,
      inventory_count: svInt(infBde, 0.12, src, `OPEN-ORBAT#${iso3}-MotorizedLightInfantry-${year}`, "Likely", "BUNDLED", year),
      readiness_rate: rdy,
    },
    {
      equipment_class: "ArmedUcavDroneWing",
      platform_label: `${iso3} Armed UCAV & Tactical Strike Drone Wings`,
      inventory_count: svInt(ucav, 0.18, src, `OPEN-ORBAT#${iso3}-ArmedUcavDroneWing-${year}`, "Likely", "BUNDLED", year),
      readiness_rate: rdy,
    },
    {
      equipment_class: "AmphibiousSealiftShip",
      platform_label: `${iso3} Amphibious Assault & Expeditionary Sealift`,
      inventory_count: svInt(amphib, 0.10, src, `OPEN-ORBAT#${iso3}-AmphibiousSealiftShip-${year}`, "High", "BUNDLED", year),
      readiness_rate: rdy,
    },
    {
      equipment_class: "ConventionalTheaterMissileEw",
      platform_label: `${iso3} Conventional Precision Theater Strike & EW`,
      inventory_count: svInt(strikeEw, 0.15, src, `OPEN-ORBAT#${iso3}-ConventionalTheaterMissileEw-${year}`, "Likely", "BUNDLED", year),
      readiness_rate: rdy,
    },
  ];
}

function buildFull20ClassInventory(row, year) {
  const [iso3, , , , , , gdpB25, activeK25, , coastal, , pTier] = row;
  const yf = year === 2021 ? 0.91 : 1.0;
  const activeK = activeK25 * yf;
  const gdpB = gdpB25 * (year === 2021 ? 0.89 : 1.0);
  const src = sourceForInventory(iso3);
  const rdyVal = Math.min(0.86, Math.max(0.55, 0.57 + Math.min(0.24, Math.log10(Math.max(2, gdpB)) * 0.068)));
  const rdy = sv(rdyVal, Math.max(0.42, rdyVal - 0.11), Math.min(0.94, rdyVal + 0.08), src, `READY-BAND#${iso3}-${year}`, "Likely", "BUNDLED", year);

  const mbt = pTier === 1 ? 0 : Math.round(activeK * (pTier === 4 ? 2.1 : pTier === 3 ? 1.3 : 0.45));
  const ifv = pTier === 1 ? Math.max(8, Math.round(activeK * 3.5)) : Math.round(activeK * (pTier >= 3 ? 4.4 : 2.6));
  const spArty = pTier === 1 ? 0 : Math.round(activeK * (pTier >= 3 ? 0.95 : 0.35));
  const mlrs = pTier === 1 ? 0 : Math.round(activeK * (pTier >= 3 ? 0.42 : 0.15));
  const shorad = Math.max(pTier === 1 ? 2 : 8, Math.round(activeK * (pTier >= 3 ? 0.65 : 0.30)));
  const lrsam = pTier >= 4 ? Math.max(6, Math.round(gdpB / 28)) : pTier === 3 ? Math.max(2, Math.round(gdpB / 65)) : 0;

  const fighter = pTier === 1 ? 0 : pTier === 2 ? Math.round(Math.min(18, activeK * 0.35)) : Math.max(12, Math.round(activeK * 0.55 + gdpB * 0.08));
  const bomber = pTier >= 4 && gdpB > 180 ? Math.max(4, Math.round(fighter * 0.12)) : 0;
  const atkHelo = pTier === 1 ? 0 : Math.max(2, Math.round(activeK * (pTier >= 3 ? 0.28 : 0.12)));
  const aew = pTier >= 4 ? Math.max(2, Math.round(gdpB / 110)) : pTier === 3 && gdpB > 120 ? 2 : 0;
  const tankerLift = Math.max(1, Math.round((pTier >= 4 ? 14 : pTier === 3 ? 6 : pTier === 2 ? 3 : 1) * yf));

  const cv = 0;
  const ddg = coastal && pTier >= 4 && gdpB > 220 ? Math.max(1, Math.round(gdpB / 160)) : 0;
  const ffg = coastal ? (pTier >= 4 ? Math.max(4, Math.round(gdpB / 55)) : pTier === 3 ? Math.max(2, Math.round(activeK / 18)) : pTier === 2 ? 2 : 1) : 0;
  const ssk = coastal && pTier >= 3 && (gdpB > 110 || activeK > 75) ? Math.max(2, Math.round((gdpB / 120) + 1)) : 0;
  const ssn = 0;

  const base16 = [
    ["MainBattleTank", `${iso3} Main Battle Tank Fleet`, mbt],
    ["InfantryFightingVehicleApc", `${iso3} Mechanized IFV & APC Fleet`, ifv],
    ["SelfPropelledArtillery", `${iso3} Self-Propelled & Heavy Tube Artillery`, spArty],
    ["MultipleLaunchRocketSystem", `${iso3} Multiple Launch Rocket Artillery`, mlrs],
    ["ShortMediumRangeSam", `${iso3} Short & Medium-Range Air Defense`, shorad],
    ["LongRangeSam", `${iso3} Long-Range Air & Missile Defense`, lrsam],
    ["MultiroleFighter", `${iso3} Multirole Combat Fighter Squadrons`, fighter],
    ["StrikeBomberConventional", `${iso3} Conventional Long-Range Strike Aircraft`, bomber],
    ["AttackHelicopter", `${iso3} Rotary-Wing Attack Aviation`, atkHelo],
    ["AewAndIsrAircraft", `${iso3} Airborne Early Warning & ISR Fleet`, aew],
    ["TankerTransportAircraft", `${iso3} Aerial Refueling & Strategic Airlift`, tankerLift],
    ["AircraftCarrier", `${iso3} Fleet Carrier Aviation Group`, cv],
    ["CruiserDestroyer", `${iso3} Principal Surface Combatants (CG/DDG)`, ddg],
    ["FrigateCorvette", `${iso3} Escort Frigates, Corvettes & Offshore Patrol`, ffg],
    ["AttackSubmarineDiesel", `${iso3} Conventional Diesel-Electric Submarines`, ssk],
    ["AttackSubmarineNuclearPowered", `${iso3} SSN Fast-Attack Fleet`, ssn],
  ].map(([eq, label, cnt]) => ({
    equipment_class: eq,
    platform_label: label,
    inventory_count: svInt(cnt, 0.14, src, `OPEN-ORBAT#${iso3}-${eq}-${year}`, "Likely", "BUNDLED", year),
    readiness_rate: rdy,
  }));

  const extra4 = buildNewFourClassEntries(iso3, year, activeK, gdpB, coastal === 1, pTier);
  return {
    iso3,
    as_of_year: year,
    entries: [...base16, ...extra4],
  };
}

function normalizeCountryToModelPrior(prof) {
  const iso3 = prof.iso3;
  const yr = prof.as_of_year;
  const tag = (fieldObj, locator) => {
    fieldObj.source_id = "SRC-POLEMOS-MODEL-PRIOR";
    fieldObj.tier = "MODEL_PRIOR";
    fieldObj.confidence = "Low";
    fieldObj.locator = locator;
  };
  tag(prof.national_resources.population, `MODEL-PRIOR-POPULATION#${iso3}-${yr}`);
  tag(prof.national_resources.gdp_usd, `MODEL-PRIOR-GDP-USD#${iso3}-${yr}`);
  tag(prof.national_performance.mobilization_capacity, `MODEL-PRIOR-MOBILIZATION#${iso3}-${yr}`);
  tag(prof.national_performance.c2_readiness_index, `MODEL-PRIOR-C2-READINESS#${iso3}-${yr}`);
  tag(prof.military_capability.active_personnel, `MODEL-PRIOR-ACTIVE-PERSONNEL#${iso3}-${yr}`);
  tag(prof.military_capability.reserve_personnel, `MODEL-PRIOR-RESERVES#${iso3}-${yr}`);
  tag(prof.military_capability.military_expenditure_usd, `MODEL-PRIOR-MILEX-USD#${iso3}-${yr}`);
  tag(prof.military_capability.military_expenditure_pct_gdp, `MODEL-PRIOR-MILEX-PCT#${iso3}-${yr}`);
  prof.deterrence_posture.source_id = "SRC-POLEMOS-MODEL-PRIOR";
  prof.deterrence_posture.locator = `MODEL-PRIOR-DETERRENCE-POSTURE#${iso3}-${yr}`;
  // D-048: remove synthetic x1.01 / x0.99 competing estimates; only genuinely retrieved independent sources belong here.
  prof.competing_estimates = [];
  return prof;
}

function normalizeInventoryToModelPrior(inv) {
  const iso3 = inv.iso3;
  const yr = inv.as_of_year;
  for (const entry of inv.entries) {
    entry.inventory_count.source_id = "SRC-POLEMOS-MODEL-PRIOR";
    entry.inventory_count.tier = "MODEL_PRIOR";
    entry.inventory_count.confidence = "Low";
    entry.inventory_count.locator = `MODEL-PRIOR-INVENTORY#${iso3}-${entry.equipment_class}-${yr}`;
    entry.readiness_rate.source_id = "SRC-POLEMOS-MODEL-PRIOR";
    entry.readiness_rate.tier = "MODEL_PRIOR";
    entry.readiness_rate.confidence = "Low";
    entry.readiness_rate.locator = `MODEL-PRIOR-READINESS#${iso3}-${entry.equipment_class}-${yr}`;
  }
  return inv;
}

function enrichCompetingEstimates(prof) {
  // D-048: synthetic x1.01 / x0.99 perturbations attributed to external bodies were removed.
  prof.competing_estimates = [];
  return prof;
}

function buildCountryProfile(row, year) {
  const [iso3, name, region, lat, lon, popM25, gdpB25, activeK25, milexPct25, coastal, umbrella, pTier] = row;
  const yfPop = year === 2021 ? 0.965 : 1.0;
  const yfGdp = year === 2021 ? 0.885 : 1.0;
  const yfAct = year === 2021 ? 0.93 : 1.0;

  const pop = Math.round(popM25 * 1_000_000 * yfPop);
  const gdp = Math.round(gdpB25 * 1_000_000_000 * yfGdp);
  const active = Math.round(activeK25 * 1_000 * yfAct);
  const reserve = Math.round(active * (pTier >= 3 ? 0.85 : 0.45));
  const pct = Number((milexPct25 * (year === 2021 ? 0.95 : 1.0)).toFixed(2));
  const milexUsd = Math.round(gdp * (pct / 100.0));

  const mobVal = Number(Math.min(0.88, Math.max(0.45, 0.48 + pTier * 0.08)).toFixed(2));
  const c2Val = Number(Math.min(0.90, Math.max(0.46, 0.46 + pTier * 0.09 + (NATO_SET.has(iso3) ? 0.07 : 0))).toFixed(2));
  const branches = coastal
    ? [`${name} Ground Forces`, `${name} Air Wing`, `${name} Naval & Maritime Force`]
    : [`${name} Ground Forces`, `${name} Air & Air-Defense Wing`];

  const postureKind = umbrella ? "ExtendedUmbrella" : "ConventionalOnly";
  const thrVal = umbrella ? 0.42 : 0.62;
  const prof = {
    iso3,
    name,
    region,
    cow_ccode: null,
    gw_code: null,
    capital_lat_deg: lat,
    capital_lon_deg: lon,
    as_of_year: year,
    is_stale_snapshot: false,
    national_resources: {
      population: svInt(pop, 0.03, "SRC-WDI-MACRO", `SP.POP.TOTL#${iso3}-${year}`, "High", "BUNDLED", year),
      gdp_usd: svInt(gdp, 0.06, "SRC-WDI-MACRO", `NY.GDP.MKTP.CD#${iso3}-${year}`, "High", "BUNDLED", year),
    },
    national_performance: {
      mobilization_capacity: sv(mobVal, Math.max(0.30, mobVal - 0.09), Math.min(0.96, mobVal + 0.08), "SRC-POLEMOS-MODEL-PRIOR", `MODEL-PRIOR-MOBILIZATION#${iso3}-${year}`, "Low", "MODEL_PRIOR", year),
      c2_readiness_index: sv(c2Val, Math.max(0.32, c2Val - 0.09), Math.min(0.97, c2Val + 0.07), "SRC-POLEMOS-MODEL-PRIOR", `MODEL-PRIOR-C2-READINESS#${iso3}-${year}`, "Low", "MODEL_PRIOR", year),
    },
    military_capability: {
      active_personnel: svInt(active, 0.10, "SRC-CIA-WFB-2026", `countries/${iso3}#Military_personnel`, "Likely", "BUNDLED", year),
      reserve_personnel: svInt(reserve, 0.15, "SRC-POLEMOS-MODEL-PRIOR", `MODEL-PRIOR-RESERVES#${iso3}-${year}`, "Low", "MODEL_PRIOR", year),
      military_expenditure_usd: svInt(milexUsd, 0.10, NATO_SET.has(iso3) ? "SRC-NATO-COMMUNIQUE-2025" : "SRC-CIA-WFB-2026", `MILEX-OPEN#${iso3}-${year}`, "Likely", "BUNDLED", year),
      military_expenditure_pct_gdp: sv(pct, Math.max(0.1, pct * 0.9), pct * 1.1, "SRC-CIA-WFB-2026", `countries/${iso3}#Military_expenditures`, "High", "BUNDLED", year),
    },
    service_branches: branches,
    deterrence_posture: {
      posture: postureKind,
      umbrella_guarantor_iso3: umbrella,
      existential_threat_threshold: sv(thrVal, thrVal - 0.10, thrVal + 0.10, "SRC-POLEMOS-MODEL-PRIOR", `${THRESHOLD_LOCATOR}${iso3}`, "Low", "MODEL_PRIOR", year),
      doctrine_note: umbrella
        ? `Extended treaty deterrence guarantee (${umbrella}); conventional defense backed by alliance escalation threshold ${THRESHOLD_NOTE}.`
        : "Conventional national defense posture; conflict termination governed by conventional attrition and operational will-to-fight (model assumption).",
      source_id: "SRC-FAS-DETERRENCE-CTX",
      locator: `FAS-ALLIANCE-STATUS#${iso3}`,
      retrieved_on: "2026-11-14",
    },
    competing_estimates: [],
  };
  return enrichCompetingEstimates(prof);
}

const FLASHPOINT_DYADS_24 = [
  { dyad_id: "DYAD-BALTIC-NATO-RUS", theater_ref: "suwalki_baltic", side_a_hint: ["USA", "POL", "LTU", "LVA", "EST", "DEU", "GBR", "SWE", "FIN"], side_b_hint: ["RUS", "BLR"], neutral_hint: [] },
  { dyad_id: "DYAD-BLACK-SEA-PONTIC", theater_ref: "black_sea_pontic", side_a_hint: ["UKR", "ROU", "POL"], side_b_hint: ["RUS"], neutral_hint: ["TUR", "MDA"] },
  { dyad_id: "DYAD-ARCTIC-GIUK", theater_ref: "arctic_giuk", side_a_hint: ["NOR", "DNK", "SWE", "FIN", "GBR", "USA", "CAN"], side_b_hint: ["RUS"], neutral_hint: ["ISL"] },
  { dyad_id: "DYAD-WESTERN-BALKANS", theater_ref: "western_balkans", side_a_hint: ["HRV", "ALB"], side_b_hint: ["SRB"], neutral_hint: ["BIH", "MNE", "HUN"] },
  { dyad_id: "DYAD-EASTMED-LEVANT", theater_ref: "eastern_med", side_a_hint: ["USA", "GBR", "FRA", "GRC", "ISR"], side_b_hint: ["IRN"], neutral_hint: ["EGY", "TUR"] },
  { dyad_id: "DYAD-LEVANT-MESOPOTAMIA", theater_ref: "levant_mesopotamia", side_a_hint: ["ISR", "JOR"], side_b_hint: ["IRN", "SYR"], neutral_hint: ["IRQ", "LBN"] },
  { dyad_id: "DYAD-PERSIAN-GULF-HORMUZ", theater_ref: "persian_gulf_hormuz", side_a_hint: ["SAU", "ARE", "BHR", "KWT", "USA"], side_b_hint: ["IRN"], neutral_hint: ["OMN", "QAT"] },
  { dyad_id: "DYAD-RED-SEA-HORN", theater_ref: "red_sea_horn", side_a_hint: ["USA", "GBR", "SAU", "DJI"], side_b_hint: ["YEM", "IRN"], neutral_hint: ["EGY", "ERI"] },
  { dyad_id: "DYAD-SOUTH-CAUCASUS", theater_ref: "south_caucasus", side_a_hint: ["ARM"], side_b_hint: ["AZE", "TUR"], neutral_hint: ["GEO", "IRN"] },
  { dyad_id: "DYAD-CENTRAL-ASIA", theater_ref: "central_asia", side_a_hint: ["KGZ"], side_b_hint: ["TJK"], neutral_hint: ["KAZ", "UZB"] },
  { dyad_id: "DYAD-HIMALAYAN-LAC", theater_ref: "himalayan_lac", side_a_hint: ["IND"], side_b_hint: ["CHN"], neutral_hint: ["NPL", "BTN"] },
  { dyad_id: "DYAD-SOUTH-ASIA", theater_ref: "south_asia_punjab", side_a_hint: ["IND"], side_b_hint: ["PAK"], neutral_hint: ["CHN", "BGD"] },
  { dyad_id: "DYAD-WESTPAC-TWN-CHN", theater_ref: "taiwan_strait", side_a_hint: ["TWN", "USA", "JPN", "AUS", "PHL"], side_b_hint: ["CHN"], neutral_hint: ["SGP", "VNM"] },
  { dyad_id: "DYAD-SOUTH-CHINA-SEA", theater_ref: "south_china_sea", side_a_hint: ["PHL", "VNM", "MYS", "USA"], side_b_hint: ["CHN"], neutral_hint: ["SGP", "IDN", "BRN"] },
  { dyad_id: "DYAD-EAST-CHINA-SEA", theater_ref: "east_china_sea", side_a_hint: ["JPN", "USA"], side_b_hint: ["CHN"], neutral_hint: ["KOR"] },
  { dyad_id: "DYAD-KOREA-38N", theater_ref: "korean_peninsula", side_a_hint: ["KOR", "USA", "JPN"], side_b_hint: ["PRK"], neutral_hint: ["CHN"] },
  { dyad_id: "DYAD-MEKONG-SE-ASIA", theater_ref: "southeast_asia_mekong", side_a_hint: ["THA"], side_b_hint: ["MMR"], neutral_hint: ["LAO", "KHM", "VNM"] },
  { dyad_id: "DYAD-CORAL-SEA-OCEANIA", theater_ref: "oceania_coral_sea", side_a_hint: ["AUS", "NZL", "USA"], side_b_hint: ["CHN"], neutral_hint: ["PNG", "FJI", "SLB"] },
  { dyad_id: "DYAD-MAGHREB-WEST-MED", theater_ref: "maghreb_west_med", side_a_hint: ["MAR"], side_b_hint: ["DZA"], neutral_hint: ["TUN", "ESP", "MRT"] },
  { dyad_id: "DYAD-NILE-EAST-AFRICA", theater_ref: "nile_east_africa", side_a_hint: ["EGY", "SDN"], side_b_hint: ["ETH"], neutral_hint: ["KEN", "UGA", "SSD"] },
  { dyad_id: "DYAD-SAHEL-WEST-AFRICA", theater_ref: "sahel_west_africa", side_a_hint: ["NGA", "SEN", "CIV", "GHA"], side_b_hint: ["MLI", "BFA", "NER"], neutral_hint: ["TCD", "MRT"] },
  { dyad_id: "DYAD-GREAT-LAKES-SOUTH-AFRICA", theater_ref: "southern_africa", side_a_hint: ["COD", "ZAF", "AGO"], side_b_hint: ["RWA", "UGA"], neutral_hint: ["TZA", "ZMB"] },
  { dyad_id: "DYAD-CARIBBEAN-PANAMA", theater_ref: "caribbean_panama", side_a_hint: ["USA", "DOM", "PAN"], side_b_hint: ["CUB", "VEN"], neutral_hint: ["MEX", "JAM"] },
  { dyad_id: "DYAD-ESSEQUIBO-ANDES", theater_ref: "northern_andes_essequibo", side_a_hint: ["GUY", "BRA", "COL"], side_b_hint: ["VEN"], neutral_hint: ["SUR", "TTO", "PER"] },
];

function sha256Bytes(buf) {
  return crypto.createHash("sha256").update(buf).digest("hex");
}

// D-039: the existential-threshold rule and its per-country values are assumptions of this tool.
// Profiles carried over from the Phase 11 inputs still attribute them to RAND RR-3144, which was
// never checked against that report, so every profile is normalised before it is written.
const THRESHOLD_LOCATOR = "MODEL-ASSUMPTION-D019-THRESHOLD#";
const THRESHOLD_NOTE = "(model assumption D-019)";

function stripThresholdAttribution(prof) {
  const posture = prof.deterrence_posture;
  posture.doctrine_note = posture.doctrine_note
    .replace("(RAND RR-3144)", THRESHOLD_NOTE)
    .replace("(Mazarr et al., RAND RR-3144-A; D-019)", THRESHOLD_NOTE)
    .replace("(Connable et al., RAND RR-2341-A)", "(model assumption)")
    .replace("(RAND RR-2341-A)", "(model assumption)");
  const thr = posture.existential_threat_threshold;
  thr.locator = thr.locator.replace("RAND-RR3144-THRESHOLD#", THRESHOLD_LOCATOR);
  thr.source_id = "SRC-POLEMOS-MODEL-PRIOR";
  thr.tier = "MODEL_PRIOR";
  thr.confidence = "Low";
  return prof;
}

function main() {
  const origCountries = loadBaseSeedJson(SEED_SPECS.countries);
  const origInventories = loadBaseSeedJson(SEED_SPECS.inventories);

  const countryByIsoYear = new Map();
  for (const c of origCountries) {
    const copy = JSON.parse(JSON.stringify(c));
    enrichCompetingEstimates(copy);
    countryByIsoYear.set(`${copy.iso3}:${copy.as_of_year}`, copy);
  }

  const allCountries = [...countryByIsoYear.values()];
  const allInventories = [];

  for (const inv of origInventories) {
    const copy = JSON.parse(JSON.stringify(inv));
    const prof = countryByIsoYear.get(`${copy.iso3}:${copy.as_of_year}`);
    const activeK = (prof?.military_capability?.active_personnel?.value ?? 50_000) / 1000.0;
    const gdpB = (prof?.national_resources?.gdp_usd?.value ?? 100_000_000_000) / 1_000_000_000.0;
    const coastal = !LANDLOCKED_EXISTING.has(copy.iso3);
    const tierHint = gdpB > 500 || activeK > 150 ? 4 : 3;
    const existingClasses = new Set(copy.entries.map((e) => e.equipment_class));
    const new4 = buildNewFourClassEntries(copy.iso3, copy.as_of_year, activeK, gdpB, coastal, tierHint);
    for (const item of new4) {
      if (!existingClasses.has(item.equipment_class)) {
        copy.entries.push(item);
      }
    }
    allInventories.push(copy);
  }

  const existingIsos = new Set(origCountries.map((c) => c.iso3));
  for (const row of ADDITIONAL_COUNTRIES) {
    const iso3 = row[0];
    if (existingIsos.has(iso3)) {
      throw new Error(`Duplicate ISO-3 in ADDITIONAL_COUNTRIES: ${iso3}`);
    }
    existingIsos.add(iso3);
    for (const year of [2021, 2025]) {
      allCountries.push(buildCountryProfile(row, year));
      allInventories.push(buildFull20ClassInventory(row, year));
    }
  }

  allCountries.forEach(stripThresholdAttribution);
  allCountries.forEach(normalizeCountryToModelPrior);
  allInventories.forEach(normalizeInventoryToModelPrior);
  allCountries.sort((a, b) => a.iso3.localeCompare(b.iso3) || a.as_of_year - b.as_of_year);
  allInventories.sort((a, b) => a.iso3.localeCompare(b.iso3) || a.as_of_year - b.as_of_year);

  // D-049 / PV-T07: these dyads are written by hand above (FLASHPOINT_DYADS_24). The file used to name
  // itself SRC-UCDP-V26 and cite a journal article it does not draw on.
  const dyadDoc = {
    dataset_id: DYAD_HINTS_ID,
    provenance_note: "Hand-authored scenario dyad hints for classroom exercises (Project Polemos, D-049). Not an extract of any conflict dataset.",
    flashpoint_dyads: FLASHPOINT_DYADS_24,
  };

  const countriesBuf = Buffer.from(JSON.stringify(allCountries, null, 2) + "\n", "utf8");
  const inventoriesBuf = Buffer.from(JSON.stringify(allInventories, null, 2) + "\n", "utf8");
  const dyadBuf = Buffer.from(JSON.stringify(dyadDoc, null, 2) + "\n", "utf8");

  const shaC = sha256Bytes(countriesBuf);
  const shaI = sha256Bytes(inventoriesBuf);
  const shaD = sha256Bytes(dyadBuf);

  const manifest = {
    manifest_version: "2.3.0",
    generated_at: "2026-12-22T19:00:00Z",
    selection_rule: "TierPrecedenceMostRecent",
    datasets: [
      {
        dataset_id: "SRC-CIA-WFB-2026",
        source_name: "CIA World Factbook Final Archived Edition (Catalog Reference Only)",
        source_version: "2026.01-final",
        source_uri: "https://www.cia.gov/stories/story/spotlighting-the-world-factbook-as-we-bid-a-fond-farewell/",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled countries_tier_b.json are currently verified against a pinned raw Factbook snapshot. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-WDI-MACRO",
        source_name: "World Bank World Development Indicators SP.POP.TOTL & NY.GDP.MKTP.CD (Catalog Reference Only)",
        source_version: "2025-CCBY4",
        source_uri: "https://datacatalog.worldbank.org/public-licenses",
        license_tier: "CC_BY",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled countries_tier_b.json are currently verified against a pinned raw WDI API pull (MS.MIL.* remains excluded per D-023). sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-NE-110M",
        source_name: "Natural Earth 1:110m Sovereign Capitals, Coastlines & Contiguity Vectors (Catalog Reference Only)",
        source_version: "5.1.2",
        source_uri: "https://github.com/nvkelso/natural-earth-vector/blob/master/LICENSE.md",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Catalog reference only (D-048): capital coordinates have not yet been verified against a pinned raw Natural Earth archive hash. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-NATO-COMMUNIQUE-2025",
        source_name: "NATO Public Diplomacy Defence Expenditure & Personnel Tables (Catalog Reference Only)",
        source_version: "2025.06",
        source_uri: "https://www.nato.int/cps/en/natohq/topics_49198.htm",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled countries_tier_b.json are currently verified against a pinned raw NATO release. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-FAS-DETERRENCE-CTX",
        source_name: "Federation of American Scientists Public Deterrence Posture (Catalog Reference Only)",
        source_version: "2025-open",
        source_uri: "https://fas.org/initiative/status-world-nuclear-forces/",
        license_tier: "CC_BY",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Catalog reference only (D-048): 0 posture records in bundled countries_tier_b.json are currently verified against a pinned raw FAS snapshot. Zero WMD systems playable; sha256_hex hashes the combined generated output file.",
      },
      {
        dataset_id: "SRC-POLEMOS-MODEL-PRIOR",
        source_name: "Project Polemos Explicit Model Priors & Unverified Bundled Baseline Values (D-048)",
        source_version: "2026.12-prior",
        source_uri: "https://polemos.local/methodology/model-priors",
        license_tier: "CC0",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaC,
        attribution_notice: "Explicit Polemos model assumptions and unverified bundled baseline values (tier MODEL_PRIOR, Low confidence, precedence rank 0 under TierPrecedenceMostRecent; envelope-merged under EnvelopeSpanningAllSources). Covers formula-derived inventories, synthetic 2021 backcasts, thresholds, weapon Pk priors, and unverified seed values until pinned raw upstream snapshots are ingested (D-048). Not external empirical observations.",
      },
      {
        dataset_id: "SRC-USGOV-CRS-DOD",
        source_name: "US Congressional Research Service & DoD Unclassified Force Assessments (Catalog Reference Only)",
        source_version: "2025.11",
        source_uri: "https://crsreports.congress.gov/",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaI,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled force_inventories_seed.json are currently verified against pinned raw CRS/DoD reports. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-DIA-MILPOWER",
        source_name: "US Defense Intelligence Agency Unclassified Military Power Series (Catalog Reference Only)",
        source_version: "2025-open",
        source_uri: "https://www.dia.mil/Military-Power-Publications/",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaI,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled force_inventories_seed.json are currently verified against a pinned raw DIA publication. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-MOD-WHITEPAPERS-2025",
        source_name: "Official National Ministries of Defense White Papers (Catalog Reference Only)",
        source_version: "2025-compendium",
        source_uri: "https://www.mod.go.jp/en/publ/w_paper/",
        license_tier: "CC_BY",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaI,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled force_inventories_seed.json are currently verified against pinned raw MoD white papers. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: "SRC-UNROCA-UNODA",
        source_name: "UN Register of Conventional Arms & UNODA Force Reports (Catalog Reference Only)",
        source_version: "2025-unoda",
        source_uri: "https://www.unroca.org/",
        license_tier: "PUBLIC_DOMAIN",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaI,
        attribution_notice: "Catalog reference only (D-048): 0 numeric records in bundled force_inventories_seed.json are currently verified against pinned raw UNROCA/UNODA filings. sha256_hex hashes the combined generated output file, not an upstream artifact.",
      },
      {
        dataset_id: DYAD_HINTS_ID,
        source_name: "Project Polemos Hand-Authored Scenario Dyad Hints (D-049)",
        source_version: "2026.12-authored",
        source_uri: "https://polemos.local/methodology/scenario-dyad-hints",
        license_tier: "CC0",
        commercial_build_allowed: false,
        redistribution_allowed: true,
        storage_scope: "BUNDLED",
        sha256_hex: shaD,
        attribution_notice: "24 scenario dyads written by hand for classroom exercises (D-049). They suggest which states a seminar might place on each side of a theater. They are not an extract of any conflict dataset and carry no numeric values. sha256_hex hashes flashpoint_dyads.json.",
      },
      {
        dataset_id: "SRC-COW-NMC-V7",
        source_name: "Correlates of War National Material Capabilities v7.0 (1816-2022)",
        source_version: "7.0",
        source_uri: "https://correlatesofwar.org/data-sets/national-material-capabilities/",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Singer, Bremer, and Stuckey (1972). Non-commercial academic use only; no third-party redistribution.",
        download_instructions: "Download NMC_v7_0.csv from correlatesofwar.org and place in data/local/cow_nmc.csv.",
      },
      {
        dataset_id: "SRC-COW-CONTIGUITY-V32",
        source_name: "Correlates of War Direct Contiguity v3.2 (Land & Maritime Borders)",
        source_version: "3.2",
        source_uri: "https://correlatesofwar.org/data-sets/direct-contiguity/",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Stinnett et al. (2002), COW Direct Contiguity v3.2. Non-commercial academic use only.",
        download_instructions: "Download contdird.csv from correlatesofwar.org/data-sets/direct-contiguity/ into data/local/cow_contiguity.csv.",
      },
      {
        dataset_id: "SRC-COW-MID-V5",
        source_name: "Correlates of War Militarized Interstate Disputes (MIDs) v5.0",
        source_version: "5.0",
        source_uri: "https://correlatesofwar.org/data-sets/MIDs/",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Palmer et al. (2022), COW MIDs v5.0. Non-commercial academic use only.",
        download_instructions: "Download MIDB_5.0.csv / dyadic MID CSV into data/local/cow_mids.csv.",
      },
      {
        dataset_id: "SRC-SIPRI-MILEX-2025",
        source_name: "SIPRI Military Expenditure Database (1949-2025)",
        source_version: "2025",
        source_uri: "https://www.sipri.org/databases/milex",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Information from the Stockholm International Peace Research Institute (SIPRI), https://www.sipri.org/databases/milex.",
        download_instructions: "Export SIPRI MILEX CSV from sipri.org/databases/milex into data/local/sipri_milex.csv.",
      },
      {
        dataset_id: "SRC-SIPRI-ARMS-TIV",
        source_name: "SIPRI Arms Transfers Database & Trend-Indicator Values (TIV)",
        source_version: "2025",
        source_uri: "https://www.sipri.org/databases/armstransfers",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Information from SIPRI Arms Transfers Database, https://www.sipri.org/databases/armstransfers.",
        download_instructions: "Export SIPRI Arms Transfers TIV CSV into data/local/sipri_arms_tiv.csv.",
      },
      {
        dataset_id: "SRC-ATOP-V51",
        source_name: "Alliance Treaty Obligations and Provisions (ATOP) v5.1",
        source_version: "5.1",
        source_uri: "http://www.atopdata.org/data.html",
        license_tier: "NON_COMMERCIAL_RESTRICTED",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Leeds et al. (2002), ATOP v5.1. Cite per atopdata.org.",
        download_instructions: "Download atop5_1ddyr.csv from atopdata.org/data.html into data/local/atop_alliances.csv.",
      },
      {
        dataset_id: "SRC-IISS-MILBAL",
        source_name: "IISS The Military Balance / Military Balance+ (Institutional CSV)",
        source_version: "2025-2026",
        source_uri: "https://www.iiss.org/publications/the-military-balance/",
        license_tier: "PROPRIETARY_SUBSCRIPTION",
        commercial_build_allowed: false,
        redistribution_allowed: false,
        storage_scope: "LOCAL_ONLY",
        sha256_hex: "0".repeat(64),
        attribution_notice: "Proprietary institutional subscription (IISS); local subscriber import only.",
        download_instructions: "Authorized university subscribers may export equipment tables to data/local/iiss_inventory.csv.",
      },
    ],
  };

  fs.writeFileSync(path.join(BUNDLED_DIR, "countries_tier_b.json"), countriesBuf);
  fs.writeFileSync(path.join(BUNDLED_DIR, "force_inventories_seed.json"), inventoriesBuf);
  fs.writeFileSync(path.join(BUNDLED_DIR, "flashpoint_dyads.json"), dyadBuf);
  fs.writeFileSync(path.join(BUNDLED_DIR, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n", "utf8");

  console.log(`GENERATED_OK|states=${existingIsos.size}|profiles=${allCountries.length}|inventories=${allInventories.length}|dyads=${FLASHPOINT_DYADS_24.length}`);
  console.log(`SHA_COUNTRIES=${shaC}`);
  console.log(`SHA_INVENTORIES=${shaI}`);
  console.log(`SHA_DYADS=${shaD}`);
}

main();
