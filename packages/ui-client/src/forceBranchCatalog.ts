import type { AggregateEquipmentClassName, ServiceBranchKindName } from "@polemos/schemas";

export interface EquipmentClassDescriptor {
  readonly id: AggregateEquipmentClassName; readonly branch: ServiceBranchKindName;
  readonly label: string; readonly roleTag: string; readonly heavyContinentalGround: boolean;
}

export interface ServiceBranchDescriptor {
  readonly id: ServiceBranchKindName; readonly title: string; readonly shortTitle: string;
  readonly subtitle: string; readonly classes: readonly EquipmentClassDescriptor[];
}

const RAW_CLS: readonly (readonly [AggregateEquipmentClassName, ServiceBranchKindName, string, string, boolean])[] = [
  ["MainBattleTank", "GroundForces", "Main Battle Tanks", "Armor", true],
  ["InfantryFightingVehicleApc", "GroundForces", "Mechanized IFV/APC", "Mech", true],
  ["MotorizedLightInfantry", "GroundForces", "Light Infantry Bdes", "Air-Deployable", false],
  ["SelfPropelledArtillery", "GroundForces", "SP Tube Artillery", "Indirect Fires", true],
  ["MultipleLaunchRocketSystem", "GroundForces", "MLRS Rocket Arty", "Deep Fires", true],
  ["MultiroleFighter", "AirForce", "Multirole Fighters", "TacAir", false],
  ["StrikeBomberConventional", "AirForce", "Conventional Strike Bombers", "Cruise Strike", false],
  ["AttackHelicopter", "AirForce", "Attack Helicopters", "Rotary CAS", false],
  ["ArmedUcavDroneWing", "AirForce", "Armed UCAV Wings", "Unmanned ISR", false],
  ["AewAndIsrAircraft", "AirForce", "AEW&C / ISR Aircraft", "Battle Mgmt", false],
  ["TankerTransportAircraft", "AirForce", "Tankers & Airlift", "Airlift (+8)", false],
  ["AircraftCarrier", "NavalForces", "Aircraft Carriers (Conventional)", "Carrier Wing", false],
  ["CruiserDestroyer", "NavalForces", "Cruisers & Destroyers", "Area AD/VLS", false],
  ["FrigateCorvette", "NavalForces", "Frigates & Corvettes", "Escort", false],
  ["AmphibiousSealiftShip", "NavalForces", "Amphibious Sealift", "Sealift (+45)", false],
  ["AttackSubmarineNuclearPowered", "NavalForces", "SSN Conventional Attack Subs", "Conventional Sub", false],
  ["AttackSubmarineDiesel", "NavalForces", "SSK Diesel Subs", "Sea Denial", false],
  ["LongRangeSam", "JointEnablers", "Long-Range SAMs", "IADS / BMD", false],
  ["ShortMediumRangeSam", "JointEnablers", "SHORAD / MRSAM", "Maneuver AD", false],
  ["ConventionalTheaterMissileEw", "JointEnablers", "Conventional Theater Missiles & EW", "Precision/EW", false],
];

const BR_META: readonly (readonly [ServiceBranchKindName, string, string, string])[] = [
  ["GroundForces", "Ground Forces", "Ground Forces", "Armor, mechanized, infantry & artillery"],
  ["AirForce", "Air Force & Aviation", "Air Force", "Fighters, bombers, rotary, UCAV, ISR & airlift"],
  ["NavalForces", "Naval & Subsurface", "Naval Forces", "Carriers, surface combatants, sealift & subs"],
  ["JointEnablers", "Air Defense & Enablers", "Air Defense & Other", "SAM shields, theater missiles & EW"],
];

export const SERVICE_BRANCH_CATALOG: readonly ServiceBranchDescriptor[] = BR_META.map(([id, title, shortTitle, subtitle]) => ({
  id, title, shortTitle, subtitle,
  classes: RAW_CLS.filter((c) => c[1] === id).map(([cid, branch, label, roleTag, heavyContinentalGround]) => ({
    id: cid, branch, label, roleTag, heavyContinentalGround,
  })),
}));

export interface DoctrinePreset {
  readonly id: string; readonly label: string; readonly description: string;
  readonly shareByClass: Readonly<Record<AggregateEquipmentClassName, number>>;
}

function mkMap(gh: number, gl: number, a: number, l: number, n: number, e: number): Readonly<Record<AggregateEquipmentClassName, number>> {
  return {
    MainBattleTank: gh, InfantryFightingVehicleApc: gh, SelfPropelledArtillery: gh, MultipleLaunchRocketSystem: gh,
    MotorizedLightInfantry: gl, MultiroleFighter: a, StrikeBomberConventional: a, AttackHelicopter: a,
    ArmedUcavDroneWing: Math.min(1, a + 0.1), AewAndIsrAircraft: a, TankerTransportAircraft: l,
    AircraftCarrier: n, CruiserDestroyer: n, FrigateCorvette: n, AmphibiousSealiftShip: l,
    AttackSubmarineNuclearPowered: n, AttackSubmarineDiesel: n, LongRangeSam: e, ShortMediumRangeSam: e, ConventionalTheaterMissileEw: e,
  };
}

export const DOCTRINE_PRESETS: readonly DoctrinePreset[] = [
  { id: "BALANCED_JOINT", label: "Balanced Joint Force", description: "40% Ground / 45% Air / 40% Navy / 45% Enablers", shareByClass: mkMap(0.4, 0.45, 0.45, 0.5, 0.4, 0.45) },
  { id: "HOMELAND_SURGE", label: "Full Homeland Mobilization", description: "75% Heavy Ground & IADS surge", shareByClass: mkMap(0.75, 0.8, 0.7, 0.65, 0.6, 0.8) },
  { id: "AIR_NAVAL_STRIKE", label: "Maritime & Air Strike", description: "75% Fleet & Air Wings", shareByClass: mkMap(0.1, 0.25, 0.7, 0.65, 0.75, 0.55) },
  { id: "PERIPHERY_LIFT", label: "Periphery Expeditionary", description: "Light infantry, UCAVs & max lift", shareByClass: mkMap(0.15, 0.55, 0.5, 0.85, 0.55, 0.4) },
  { id: "AIR_DENIAL_A2AD", label: "Integrated A2/AD Shield", description: "80% SAMs, EW, SSKs & Fighters", shareByClass: mkMap(0.35, 0.45, 0.55, 0.35, 0.4, 0.85) },
];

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
