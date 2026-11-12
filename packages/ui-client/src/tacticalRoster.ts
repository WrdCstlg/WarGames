import type { GeoCoordWgs84Dto, ScaleTierName } from "@polemos/schemas";
import type { SessionRoleName } from "./GatewayClient.js";

export interface TacticalTrackEntry {
  readonly id: number;
  readonly callsign: string;
  readonly sidc2525e: string;
  readonly nativeScale: ScaleTierName;
  readonly posWgs84: GeoCoordWgs84Dto;
  readonly confidencePct: number;
  readonly cepMeters: number;
  readonly sourceChannel: string;
  readonly visibleToRoles: readonly SessionRoleName[];
}

const LOCAL_TACTICAL_ROSTER: readonly TacticalTrackEntry[] = [
  {
    id: 101,
    callsign: "1-66 AR BN (BLUE C2)",
    sidc2525e: "10031000161211000000",
    nativeScale: "Operational",
    posWgs84: { lat_deg: 54.1824, lon_deg: 22.8912, alt_m: 148 },
    confidencePct: 99,
    cepMeters: 8,
    sourceChannel: "Blue Force Tracker",
    visibleToRoles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 102,
    callsign: "VIPER-21 OCA FLIGHT",
    sidc2525e: "10030100151101000000",
    nativeScale: "Tactical",
    posWgs84: { lat_deg: 54.341, lon_deg: 22.615, alt_m: 7850 },
    confidencePct: 98,
    cepMeters: 15,
    sourceChannel: "Link-16 Air Picture",
    visibleToRoles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 7001,
    callsign: "TRACK-7001 (SUSPECTED ARMOR)",
    sidc2525e: "10061000161211000000",
    nativeScale: "Tactical",
    posWgs84: { lat_deg: 54.5, lon_deg: 20.2, alt_m: 34 },
    confidencePct: 68,
    cepMeters: 420,
    sourceChannel: "EO/SAR Sensor Contact",
    visibleToRoles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 7002,
    callsign: "CONTACT-7002 (SUBSURFACE)",
    sidc2525e: "10013500001100000000",
    nativeScale: "Operational",
    posWgs84: { lat_deg: 55.1205, lon_deg: 19.442, alt_m: -65 },
    confidencePct: 54,
    cepMeters: 950,
    sourceChannel: "Passive Towed Array",
    visibleToRoles: ["BlueCommand", "GreenNeutral", "WhiteCellAdjudicator"],
  },
  {
    id: 201,
    callsign: "2ND MOTOR RIFLE REGT (RED C2)",
    sidc2525e: "10061000171210000000",
    nativeScale: "Operational",
    posWgs84: { lat_deg: 54.688, lon_deg: 20.612, alt_m: 52 },
    confidencePct: 99,
    cepMeters: 10,
    sourceChannel: "Red Command Net",
    visibleToRoles: ["RedCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 301,
    callsign: "BALTIC MARITIME CORRIDOR",
    sidc2525e: "10043000181200000000",
    nativeScale: "Strategic",
    posWgs84: { lat_deg: 55.41, lon_deg: 18.92, alt_m: 0 },
    confidencePct: 92,
    cepMeters: 45,
    sourceChannel: "AIS Coastal Radar",
    visibleToRoles: ["BlueCommand", "RedCommand", "GreenNeutral", "WhiteCellAdjudicator"],
  },
  {
    id: 401,
    callsign: "SENTINEL-LEO ISR PASS",
    sidc2525e: "10030500251100000000",
    nativeScale: "Strategic",
    posWgs84: { lat_deg: 54.9, lon_deg: 21.3, alt_m: 515000 },
    confidencePct: 99,
    cepMeters: 25,
    sourceChannel: "Orbital Ephemeris",
    visibleToRoles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
];

export function getVisibleRosterForRole(role: SessionRoleName): readonly TacticalTrackEntry[] {
  return LOCAL_TACTICAL_ROSTER.filter((item) => item.visibleToRoles.includes(role));
}
