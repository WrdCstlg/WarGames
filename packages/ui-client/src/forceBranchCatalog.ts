import type { AggregateEquipmentClassName, ServiceBranchKindName } from "@polemos/schemas";

export interface EquipmentClassDescriptor {
  readonly id: AggregateEquipmentClassName;
  readonly branch: ServiceBranchKindName;
  readonly label: string;
  readonly roleTag: string;
  readonly heavyContinentalGround: boolean;
}

export interface ServiceBranchDescriptor {
  readonly id: ServiceBranchKindName;
  readonly title: string;
  readonly shortTitle: string;
  readonly subtitle: string;
  readonly classes: readonly EquipmentClassDescriptor[];
}

export const SERVICE_BRANCH_CATALOG: readonly ServiceBranchDescriptor[] = [
  {
    id: "GroundForces",
    title: "Ground Forces (Army & Marines)",
    shortTitle: "Ground Forces",
    subtitle: "Armored maneuver, mechanized brigades, light infantry, tube & rocket artillery",
    classes: [
      { id: "MainBattleTank", branch: "GroundForces", label: "Main Battle Tanks (MBT)", roleTag: "Heavy Armor", heavyContinentalGround: true },
      { id: "InfantryFightingVehicleApc", branch: "GroundForces", label: "Mechanized IFVs & Armored Carriers", roleTag: "Mechanized Maneuver", heavyContinentalGround: true },
      { id: "MotorizedLightInfantry", branch: "GroundForces", label: "Motorized, Airborne & Light Infantry Bdes", roleTag: "Air-Deployable Ground", heavyContinentalGround: false },
      { id: "SelfPropelledArtillery", branch: "GroundForces", label: "Self-Propelled Tube Artillery (155mm/152mm)", roleTag: "Indirect Fires", heavyContinentalGround: true },
      { id: "MultipleLaunchRocketSystem", branch: "GroundForces", label: "Multiple Launch Rocket Systems (MLRS)", roleTag: "Deep Fires", heavyContinentalGround: true },
    ],
  },
  {
    id: "AirForce",
    title: "Air Force & Unmanned Aviation",
    shortTitle: "Air Force",
    subtitle: "Air superiority, conventional standoff bombers, attack helicopters, UCAVs, ISR & strategic airlift",
    classes: [
      { id: "MultiroleFighter", branch: "AirForce", label: "Multirole & Air-Superiority Fighters", roleTag: "4th/5th-Gen TacAir", heavyContinentalGround: false },
      { id: "StrikeBomberConventional", branch: "AirForce", label: "Conventional Strike Bombers", roleTag: "Long-Range Cruise Strike", heavyContinentalGround: false },
      { id: "AttackHelicopter", branch: "AirForce", label: "Attack & Armed Recon Helicopters", roleTag: "Rotary Close Support", heavyContinentalGround: false },
      { id: "ArmedUcavDroneWing", branch: "AirForce", label: "Armed UCAV & Loitering Munition Wings", roleTag: "Unmanned Strike/ISR", heavyContinentalGround: false },
      { id: "AewAndIsrAircraft", branch: "AirForce", label: "AEW&C, Maritime Patrol & ISR Aircraft", roleTag: "Airborne Battle Mgmt", heavyContinentalGround: false },
      { id: "TankerTransportAircraft", branch: "AirForce", label: "Aerial Refueling Tankers & Strategic Airlift", roleTag: "Expeditionary Airlift (+8 Heavy)", heavyContinentalGround: false },
    ],
  },
  {
    id: "NavalForces",
    title: "Naval Forces & Subsurface Fleet",
    shortTitle: "Naval Forces",
    subtitle: "Carrier strike groups, surface combatants, amphibious sealift ships & attack submarines",
    classes: [
      { id: "AircraftCarrier", branch: "NavalForces", label: "Aircraft Carriers (CV / CVN Conventional)", roleTag: "Blue-Water Air Wing", heavyContinentalGround: false },
      { id: "CruiserDestroyer", branch: "NavalForces", label: "Guided-Missile Cruisers & Destroyers", roleTag: "Area Defense & VLS Strike", heavyContinentalGround: false },
      { id: "FrigateCorvette", branch: "NavalForces", label: "Multi-Mission Frigates & Littoral Corvettes", roleTag: "Sea-Control Escort", heavyContinentalGround: false },
      { id: "AmphibiousSealiftShip", branch: "NavalForces", label: "Amphibious Assault (LHD/LPD) & Sealift Ships", roleTag: "Expeditionary Sealift (+45 Heavy)", heavyContinentalGround: false },
      { id: "AttackSubmarineNuclearPowered", branch: "NavalForces", label: "Nuclear-Powered Attack Submarines (SSN)", roleTag: "Conventional Torpedo/Cruise", heavyContinentalGround: false },
      { id: "AttackSubmarineDiesel", branch: "NavalForces", label: "Diesel-Electric / AIP Submarines (SSK)", roleTag: "Littoral Sea Denial", heavyContinentalGround: false },
    ],
  },
  {
    id: "JointEnablers",
    title: "Joint Air Defense, Missiles & EW",
    shortTitle: "Air Defense & Other",
    subtitle: "Integrated SAM shields, SHORAD umbrellas, conventional theater ballistic/cruise missiles & EW",
    classes: [
      { id: "LongRangeSam", branch: "JointEnablers", label: "Long-Range Strategic SAM Batteries", roleTag: "Theater IADS / BMD", heavyContinentalGround: false },
      { id: "ShortMediumRangeSam", branch: "JointEnablers", label: "Short & Medium-Range Air Defense (SHORAD)", roleTag: "Maneuver Force Shield", heavyContinentalGround: false },
      { id: "ConventionalTheaterMissileEw", branch: "JointEnablers", label: "Conventional Theater Missiles (SRBM/GLCM) & EW", roleTag: "Precision Fires & Jamming", heavyContinentalGround: false },
    ],
  },
] as const;

export interface DoctrinePreset {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  readonly shareByClass: Readonly<Record<AggregateEquipmentClassName, number>>;
}

function makeShareMap(groundHeavy: number, groundLight: number, air: number, lift: number, navy: number, enablers: number): Readonly<Record<AggregateEquipmentClassName, number>> {
  return {
    MainBattleTank: groundHeavy, InfantryFightingVehicleApc: groundHeavy, SelfPropelledArtillery: groundHeavy, MultipleLaunchRocketSystem: groundHeavy,
    MotorizedLightInfantry: groundLight,
    MultiroleFighter: air, StrikeBomberConventional: air, AttackHelicopter: air, ArmedUcavDroneWing: Math.min(1, air + 0.1), AewAndIsrAircraft: air,
    TankerTransportAircraft: lift,
    AircraftCarrier: navy, CruiserDestroyer: navy, FrigateCorvette: navy, AmphibiousSealiftShip: lift, AttackSubmarineNuclearPowered: navy, AttackSubmarineDiesel: navy,
    LongRangeSam: enablers, ShortMediumRangeSam: enablers, ConventionalTheaterMissileEw: enablers,
  };
}

export const DOCTRINE_PRESETS: readonly DoctrinePreset[] = [
  { id: "BALANCED_JOINT", label: "Balanced Joint Force", description: "40% Ground / 45% Air / 40% Navy / 45% Enablers", shareByClass: makeShareMap(0.40, 0.45, 0.45, 0.50, 0.40, 0.45) },
  { id: "HOMELAND_SURGE", label: "Full Homeland Mobilization", description: "75% Heavy Ground & IADS surge for core security competition", shareByClass: makeShareMap(0.75, 0.80, 0.70, 0.65, 0.60, 0.80) },
  { id: "AIR_NAVAL_STRIKE", label: "Maritime & Air Strike", description: "75% Fleet & Air Wings, minimal continental armor", shareByClass: makeShareMap(0.10, 0.25, 0.70, 0.65, 0.75, 0.55) },
  { id: "PERIPHERY_LIFT", label: "Periphery Expeditionary Force", description: "Light infantry, UCAVs, carriers & max airlift/sealift for distant theaters", shareByClass: makeShareMap(0.15, 0.55, 0.50, 0.85, 0.55, 0.40) },
  { id: "AIR_DENIAL_A2AD", label: "Integrated A2/AD Shield", description: "80% Long-Range SAMs, Theater Missiles/EW, SSKs & Fighters", shareByClass: makeShareMap(0.35, 0.45, 0.55, 0.35, 0.40, 0.85) },
] as const;

export const ALLIANCE_BLOC_PRESETS = [
  { id: "NATO_CORE", label: "NATO Forward", members: ["USA", "GBR", "FRA", "DEU", "POL", "EST", "LVA", "LTU", "FIN", "SWE", "NOR", "NLD"] },
  { id: "INDO_PAC_ALLY", label: "US + Indo-Pacific", members: ["USA", "JPN", "KOR", "AUS", "PHL", "TWN"] },
  { id: "AUKUS", label: "AUKUS", members: ["USA", "GBR", "AUS"] },
  { id: "GCC_SHIELD", label: "GCC Shield", members: ["SAU", "ARE", "QAT", "KWT", "BHR", "OMN"] },
  { id: "CSTO_EAST", label: "CSTO Core", members: ["RUS", "BLR", "KAZ", "KGZ", "TJK"] },
  { id: "ECOWAS_CORE", label: "West Africa Bloc", members: ["NGA", "GHA", "SEN", "CIV"] },
] as const;

export function macroContinentGroup(region: string): string {
  if (region.includes("Europe") || region.includes("Balkans")) return "Europe";
  if (region.includes("Middle East") || region.includes("North Africa")) return "MENA";
  if (region.includes("East Asia") || region.includes("Southeast") || region.includes("Oceania")) return "Indo-Pacific";
  if (region.includes("Eurasia") || region.includes("South Asia") || region.includes("Caucasus") || region.includes("Central Asia")) return "Eurasia & S. Asia";
  if (region.includes("Africa")) return "Sub-Saharan Africa";
  if (region.includes("America") || region.includes("Caribbean")) return "Americas";
  return "Other";
}
