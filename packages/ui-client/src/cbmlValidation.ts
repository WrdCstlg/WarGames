import type { C2ChannelName, CbmlOrderEnvelopeDto, DomainName } from "@polemos/schemas";
import { ROLE_POLICIES, type SessionRoleName } from "./GatewayClient.js";
import type { TacticalTrackEntry } from "./tacticalRoster.js";

const CHANNELS: readonly C2ChannelName[] = [
  "Fiber",
  "Satcom",
  "VhfTactical",
  "HfBeyondLos",
  "AcousticSub",
];
const DOMAINS: readonly DomainName[] = [
  "Land",
  "Air",
  "MaritimeSurface",
  "Subsurface",
  "Space",
  "Cyber",
];
const ENV_KEYS = [
  "order_id",
  "issuer_id",
  "faction_id",
  "target_unit_ids",
  "issued_tick",
  "c2_channel",
  "payload_type",
  "payload",
] as const;

const isInt = (v: unknown, min: number, max = 1e9): v is number =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max;
const isStr = (v: unknown, max: number): v is string =>
  typeof v === "string" && v.length >= 1 && v.length <= max;
const isRec = (v: unknown): v is Record<string, unknown> =>
  Boolean(v) && typeof v === "object" && !Array.isArray(v);
const exactKeys = (obj: Record<string, unknown>, allowed: readonly string[]): boolean => {
  const keys = Object.keys(obj);
  return keys.length === allowed.length && keys.every((k) => allowed.includes(k));
};

export function buildOrderTemplate(
  kind: "MoveOrder" | "EngageOrder",
  role: SessionRoleName,
  track: TacticalTrackEntry
): CbmlOrderEnvelopeDto {
  const factionId = Math.max(1, ROLE_POLICIES[role].viewerFactionId);
  if (kind === "EngageOrder") {
    return {
      order_id: `ORD-ENG-${track.id}`,
      issuer_id: `${role}-C2`,
      faction_id: factionId,
      target_unit_ids: [101],
      issued_tick: 12,
      c2_channel: "VhfTactical",
      payload_type: "EngageOrder",
      payload: {
        kind: "EngageOrder",
        target_track_or_node_id: track.id,
        munition_sku_id: "SKU-120MM-APFSDS",
        salvo_count: 16,
        max_range_m: 3800,
      },
    };
  }
  return {
    order_id: `ORD-MOV-${track.id}`,
    issuer_id: `${role}-C2`,
    faction_id: factionId,
    target_unit_ids: [track.id],
    issued_tick: 12,
    c2_channel: "Satcom",
    payload_type: "MoveOrder",
    payload: {
      kind: "MoveOrder",
      waypoints: [
        {
          lat_deg: Number((track.posWgs84.lat_deg + 0.045).toFixed(4)),
          lon_deg: Number((track.posWgs84.lon_deg + 0.06).toFixed(4)),
          alt_m: track.posWgs84.alt_m,
        },
      ],
      speed_limit_mps: 14.5,
      domain: "Land",
    },
  };
}

export function validateCbmlOrderJson(rawJson: string): readonly string[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return ["Invalid JSON syntax."];
  }
  if (!isRec(parsed)) return ["Order root must be a JSON object."];
  const errs: string[] = [];
  if (!exactKeys(parsed, ENV_KEYS)) errs.push("Envelope must match the 8 C-BML schema keys.");
  if (!isStr(parsed["order_id"], 128)) errs.push("order_id must be 1..128 chars.");
  if (!isStr(parsed["issuer_id"], 128)) errs.push("issuer_id must be 1..128 chars.");
  if (!isInt(parsed["faction_id"], 1, 65535)) errs.push("faction_id must be in [1, 65535].");
  const units = parsed["target_unit_ids"];
  if (!Array.isArray(units) || units.length < 1 || units.length > 256 || !units.every((n) => isInt(n, 1))) {
    errs.push("target_unit_ids requires 1..256 positive integers.");
  }
  if (!isInt(parsed["issued_tick"], 0)) errs.push("issued_tick must be >= 0.");
  if (typeof parsed["c2_channel"] !== "string" || !CHANNELS.includes(parsed["c2_channel"] as C2ChannelName)) {
    errs.push("Invalid c2_channel.");
  }
  const pay = parsed["payload"];
  if (!isRec(pay)) return [...errs, "payload must be an object."];
  if (parsed["payload_type"] !== pay["kind"]) errs.push("payload_type must equal payload.kind.");

  if (pay["kind"] === "MoveOrder") {
    if (!exactKeys(pay, ["kind", "waypoints", "speed_limit_mps", "domain"])) {
      errs.push("MoveOrder keys mismatch.");
    }
    const wps = pay["waypoints"];
    const validWps =
      Array.isArray(wps) &&
      wps.length >= 1 &&
      wps.length <= 128 &&
      wps.every(
        (w) =>
          isRec(w) &&
          exactKeys(w, ["lat_deg", "lon_deg", "alt_m"]) &&
          typeof w["lat_deg"] === "number" && w["lat_deg"] >= -90 && w["lat_deg"] <= 90 &&
          typeof w["lon_deg"] === "number" && w["lon_deg"] >= -180 && w["lon_deg"] <= 180 &&
          typeof w["alt_m"] === "number" && w["alt_m"] >= -15000 && w["alt_m"] <= 1e8
      );
    if (!validWps) errs.push("MoveOrder.waypoints require 1..128 valid WGS-84 points.");
    if (typeof pay["speed_limit_mps"] !== "number" || pay["speed_limit_mps"] <= 0 || pay["speed_limit_mps"] > 10000) {
      errs.push("speed_limit_mps must be in (0, 10000].");
    }
    if (typeof pay["domain"] !== "string" || !DOMAINS.includes(pay["domain"] as DomainName)) {
      errs.push("Invalid MoveOrder.domain.");
    }
  } else if (pay["kind"] === "EngageOrder") {
    if (!exactKeys(pay, ["kind", "target_track_or_node_id", "munition_sku_id", "salvo_count", "max_range_m"])) {
      errs.push("EngageOrder keys mismatch.");
    }
    if (!isInt(pay["target_track_or_node_id"], 1)) errs.push("target_track_or_node_id must be >= 1.");
    if (!isStr(pay["munition_sku_id"], 64)) errs.push("munition_sku_id must be 1..64 chars.");
    if (!isInt(pay["salvo_count"], 0, 10000)) errs.push("salvo_count must be in [0, 10000].");
    if (typeof pay["max_range_m"] !== "number" || pay["max_range_m"] <= 0) errs.push("max_range_m must be > 0.");
  } else {
    errs.push("payload.kind must be MoveOrder or EngageOrder.");
  }
  return errs;
}
