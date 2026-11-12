import type { GeoCoordWgs84Dto, ScaleTierName } from "@polemos/schemas";
import type { SessionRoleName } from "./GatewayClient.js";

export interface TacticalTrackEntry {
  readonly id: number;
  readonly fac: 1 | 2 | 3;
  readonly sensor: boolean;
  readonly callsign: string;
  readonly sidc: string;
  readonly scale: ScaleTierName;
  readonly pos: GeoCoordWgs84Dto;
  readonly conf: number;
  readonly cep: number;
  readonly src: string;
  readonly roles: readonly SessionRoleName[];
}

const ROSTER: readonly TacticalTrackEntry[] = [
  {
    id: 101, fac: 1, sensor: false, callsign: "1-66 AR BN (BLUE C2)",
    sidc: "10031000161211000000", scale: "Operational",
    pos: { lat_deg: 54.1824, lon_deg: 22.8912, alt_m: 148 },
    conf: 99, cep: 8, src: "Blue Force Tracker", roles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 102, fac: 1, sensor: false, callsign: "VIPER-21 OCA FLIGHT",
    sidc: "10030100151101000000", scale: "Tactical",
    pos: { lat_deg: 54.341, lon_deg: 22.615, alt_m: 7850 },
    conf: 98, cep: 15, src: "Link-16 Air", roles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 7001, fac: 2, sensor: true, callsign: "TRACK-7001 (RED VANGUARD)",
    sidc: "10061000151211000000", scale: "Tactical",
    pos: { lat_deg: 54.201, lon_deg: 22.916, alt_m: 150 },
    conf: 68, cep: 420, src: "EO/SAR Contact", roles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 7002, fac: 2, sensor: true, callsign: "CONTACT-7002 (SUBSURFACE)",
    sidc: "10013500001100000000", scale: "Operational",
    pos: { lat_deg: 55.1205, lon_deg: 19.442, alt_m: -65 },
    conf: 54, cep: 950, src: "Towed Array", roles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 201, fac: 2, sensor: false, callsign: "2ND MRR REGT (RED C2)",
    sidc: "10061000171210000000", scale: "Operational",
    pos: { lat_deg: 54.688, lon_deg: 20.612, alt_m: 52 },
    conf: 99, cep: 10, src: "Red C2 Net", roles: ["RedCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 8001, fac: 1, sensor: true, callsign: "RADAR-8001 (BLUE AR EST)",
    sidc: "10031000161211000000", scale: "Operational",
    pos: { lat_deg: 54.18, lon_deg: 22.888, alt_m: 145 },
    conf: 71, cep: 510, src: "CB Radar", roles: ["RedCommand", "WhiteCellAdjudicator"],
  },
  {
    id: 301, fac: 3, sensor: false, callsign: "BALTIC MARITIME CORRIDOR",
    sidc: "10043000181200000000", scale: "Strategic",
    pos: { lat_deg: 55.41, lon_deg: 18.92, alt_m: 0 },
    conf: 92, cep: 65, src: "Coastal AIS",
    roles: ["BlueCommand", "RedCommand", "GreenNeutral", "WhiteCellAdjudicator"],
  },
  {
    id: 401, fac: 1, sensor: false, callsign: "SENTINEL-LEO ISR",
    sidc: "10030500251100000000", scale: "Strategic",
    pos: { lat_deg: 54.9, lon_deg: 21.3, alt_m: 515000 },
    conf: 99, cep: 25, src: "Orbital Ephemeris", roles: ["BlueCommand", "WhiteCellAdjudicator"],
  },
];

export function getVisibleRosterForRole(role: SessionRoleName): readonly TacticalTrackEntry[] {
  return ROSTER.filter((t) => t.roles.includes(role));
}
