import type {
  C2ChannelName,
  CbmlOrderEnvelopeDto,
  DomainName,
  GeoCoordWgs84Dto,
} from "@polemos/schemas";
import { ROLE_POLICIES, type SessionRoleName } from "./GatewayClient.js";
import type { TacticalTrackEntry } from "./tacticalRoster.js";

const CHANNELS: readonly C2ChannelName[] = ["Fiber", "Satcom", "VhfTactical", "HfBeyondLos", "AcousticSub"];
const DOMAINS: readonly DomainName[] = ["Land", "Air", "MaritimeSurface", "Subsurface", "Space", "Cyber"];
const ENV_KEYS = [
  "order_id", "issuer_id", "faction_id", "target_unit_ids",
  "issued_tick", "c2_channel", "payload_type", "payload",
] as const;

const isInt = (v: unknown, min: number, max = 1e9): v is number =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max;
const isStr = (v: unknown, max: number): v is string =>
  typeof v === "string" && v.length >= 1 && v.length <= max;
const isRec = (v: unknown): v is Record<string, unknown> =>
  Boolean(v) && typeof v === "object" && !Array.isArray(v);
const hasKeys = (o: Record<string, unknown>, k: readonly string[]): boolean => {
  const keys = Object.keys(o);
  return keys.length === k.length && keys.every((x) => k.includes(x));
};

export interface OrderOverlayVector {
  readonly kind: "MoveOrder" | "EngageOrder";
  readonly shooter: number;
  readonly target?: number;
  readonly wp?: GeoCoordWgs84Dto;
}

export function buildOrderTemplate(
  kind: "MoveOrder" | "EngageOrder",
  role: SessionRoleName,
  trk: TacticalTrackEntry,
  seq = 1
): CbmlOrderEnvelopeDto {
  const red = role === "RedCommand" || (role === "WhiteCellAdjudicator" && trk.fac === 2 && !trk.sensor);
  const viewerFac = Math.max(1, ROLE_POLICIES[role].faction);

  if (kind === "EngageOrder") {
    const shooter = red ? 201 : 101;
    const target = red ? 101 : 7001;
    return {
      order_id: `ORD-ENG-${shooter}-${target}-S${seq}`,
      issuer_id: `${role}-C2`,
      faction_id: red ? 2 : 1,
      target_unit_ids: [shooter],
      issued_tick: seq,
      c2_channel: "VhfTactical",
      payload_type: "EngageOrder",
      payload: {
        kind: "EngageOrder",
        target_track_or_node_id: target,
        munition_sku_id: red ? "SKU-152MM-KRASNOPOL" : "SKU-120MM-APFSDS",
        salvo_count: red ? 12 : 16,
        max_range_m: red ? 250000 : 6000,
      },
    };
  }

  const own = !trk.sensor && (role === "WhiteCellAdjudicator" || trk.fac === viewerFac);
  const mover = own ? trk.id : red ? 201 : 101;
  const domain: DomainName = mover === 102 ? "Air" : mover === 401 ? "Space" : mover === 301 ? "MaritimeSurface" : "Land";
  return {
    order_id: `ORD-MOV-${mover}-S${seq}`,
    issuer_id: `${role}-C2`,
    faction_id: own ? trk.fac : red ? 2 : 1,
    target_unit_ids: [mover],
    issued_tick: seq,
    c2_channel: "Satcom",
    payload_type: "MoveOrder",
    payload: {
      kind: "MoveOrder",
      waypoints: [{
        lat_deg: Number((trk.pos.lat_deg + 0.035).toFixed(4)),
        lon_deg: Number((trk.pos.lon_deg + 0.045).toFixed(4)),
        alt_m: Math.max(0, trk.pos.alt_m),
      }],
      speed_limit_mps: mover === 102 ? 240 : 16.5,
      domain,
    },
  };
}

export function extractOrderOverlay(raw: string): OrderOverlayVector | null {
  try {
    const p: unknown = JSON.parse(raw);
    if (!isRec(p) || !Array.isArray(p["target_unit_ids"])) return null;
    const shooter = p["target_unit_ids"][0];
    const pay = p["payload"];
    if (typeof shooter !== "number" || !isRec(pay)) return null;
    if (pay["kind"] === "EngageOrder" && typeof pay["target_track_or_node_id"] === "number") {
      return { kind: "EngageOrder", shooter, target: pay["target_track_or_node_id"] };
    }
    if (pay["kind"] === "MoveOrder" && Array.isArray(pay["waypoints"]) && isRec(pay["waypoints"][0])) {
      const w = pay["waypoints"][0];
      if (typeof w["lat_deg"] === "number" && typeof w["lon_deg"] === "number") {
        return { kind: "MoveOrder", shooter, wp: { lat_deg: w["lat_deg"], lon_deg: w["lon_deg"], alt_m: Number(w["alt_m"] ?? 0) } };
      }
    }
  } catch {
    return null;
  }
  return null;
}

export function validateCbmlOrderJson(raw: string): readonly string[] {
  let p: unknown;
  try {
    p = JSON.parse(raw);
  } catch {
    return ["Invalid JSON syntax."];
  }
  if (!isRec(p)) return ["Root must be an object."];
  const e: string[] = [];
  if (!hasKeys(p, ENV_KEYS)) e.push("Envelope requires the 8 C-BML keys.");
  if (!isStr(p["order_id"], 128)) e.push("Invalid order_id.");
  if (!isStr(p["issuer_id"], 128)) e.push("Invalid issuer_id.");
  if (!isInt(p["faction_id"], 1, 65535)) e.push("Invalid faction_id.");
  const u = p["target_unit_ids"];
  if (!Array.isArray(u) || u.length < 1 || u.length > 256 || !u.every((n) => isInt(n, 1))) {
    e.push("Invalid target_unit_ids.");
  }
  if (!isInt(p["issued_tick"], 0)) e.push("Invalid issued_tick.");
  if (typeof p["c2_channel"] !== "string" || !CHANNELS.includes(p["c2_channel"] as C2ChannelName)) {
    e.push("Invalid c2_channel.");
  }
  const pay = p["payload"];
  if (!isRec(pay)) return [...e, "Missing payload."];
  if (p["payload_type"] !== pay["kind"]) e.push("payload_type mismatch.");
  if (pay["kind"] === "MoveOrder") {
    if (!hasKeys(pay, ["kind", "waypoints", "speed_limit_mps", "domain"])) e.push("MoveOrder keys mismatch.");
    const wps = pay["waypoints"];
    if (!Array.isArray(wps) || wps.length < 1 || wps.length > 128 || !wps.every((w) =>
      isRec(w) && hasKeys(w, ["lat_deg", "lon_deg", "alt_m"]) &&
      typeof w["lat_deg"] === "number" && Math.abs(w["lat_deg"]) <= 90 &&
      typeof w["lon_deg"] === "number" && Math.abs(w["lon_deg"]) <= 180 &&
      typeof w["alt_m"] === "number" && w["alt_m"] >= -15000 && w["alt_m"] <= 1e8
    )) e.push("Invalid WGS-84 waypoints.");
    if (typeof pay["speed_limit_mps"] !== "number" || pay["speed_limit_mps"] <= 0 || pay["speed_limit_mps"] > 10000) {
      e.push("Invalid speed_limit_mps.");
    }
    if (typeof pay["domain"] !== "string" || !DOMAINS.includes(pay["domain"] as DomainName)) e.push("Invalid domain.");
  } else if (pay["kind"] === "EngageOrder") {
    if (!hasKeys(pay, ["kind", "target_track_or_node_id", "munition_sku_id", "salvo_count", "max_range_m"])) {
      e.push("EngageOrder keys mismatch.");
    }
    if (!isInt(pay["target_track_or_node_id"], 1)) e.push("Invalid target_track_or_node_id.");
    if (!isStr(pay["munition_sku_id"], 64)) e.push("Invalid munition_sku_id.");
    if (!isInt(pay["salvo_count"], 1, 10000)) e.push("Invalid salvo_count.");
    if (typeof pay["max_range_m"] !== "number" || pay["max_range_m"] <= 0) e.push("Invalid max_range_m.");
  } else {
    e.push("Unsupported payload.kind.");
  }
  return e;
}
