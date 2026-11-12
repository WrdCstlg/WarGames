import type { PerceptualFilterModeName, ScaleTierName } from "@polemos/schemas";
import {
  inspectPlwsFrame,
  resolveGatewayEndpoints,
  type PlwsFrameSummary,
} from "./plwsWire.js";

export type { PlwsFrameSummary };
export { resolveGatewayEndpoints };

export type SessionRoleName =
  | "BlueCommand"
  | "RedCommand"
  | "GreenNeutral"
  | "WhiteCellAdjudicator";

export type GatewayConnectionStatus = "PROBING" | "ONLINE" | "OFFLINE";

export const DEFAULT_GATEWAY_URL = "http://127.0.0.1:18088";
export const STANDALONE_GATEWAY_URL = "http://127.0.0.1:8080";
export const DEFAULT_RUN_ID = "cloud-theater-01";
export const SESSION_ROLES: readonly SessionRoleName[] = [
  "BlueCommand",
  "RedCommand",
  "GreenNeutral",
  "WhiteCellAdjudicator",
];
export const SCALE_TIERS: readonly ScaleTierName[] = ["Tactical", "Operational", "Strategic"];

export interface RolePolicyDescriptor {
  readonly faction: number;
  readonly mode: PerceptualFilterModeName;
  readonly canOrder: boolean;
  readonly summary: string;
}

export const ROLE_POLICIES: Readonly<Record<SessionRoleName, RolePolicyDescriptor>> = {
  BlueCommand: {
    faction: 1, mode: "FactionSensorFiltered", canOrder: true,
    summary: "Faction 1 C2 + EO/SAR tracks; Red ground truth stripped.",
  },
  RedCommand: {
    faction: 2, mode: "FactionSensorFiltered", canOrder: true,
    summary: "Faction 2 C2 + radar tracks; Blue ground truth stripped.",
  },
  GreenNeutral: {
    faction: 3, mode: "FactionSensorFiltered", canOrder: false,
    summary: "Faction 3 observer: AIS only; orders rejected HTTP 403.",
  },
  WhiteCellAdjudicator: {
    faction: 0, mode: "WhiteCellGroundTruth", canOrder: true,
    summary: "Adjudicator: full 6-unit ground-truth ECS & PLWS audit.",
  },
};

export const SCALE_DESCRIPTIONS: Readonly<Record<ScaleTierName, string>> = {
  Tactical: "WGS-84 LOS + ChaCha8Rng Hughes salvo.",
  Operational: "Vincenty maneuver + RK4 Lanchester.",
  Strategic: "Theater corridors, LEO ISR & MORS mass.",
};

export interface SessionStatusSnapshot {
  readonly tick: number;
  readonly sha: string;
  readonly tracks: number;
  readonly truth: number | null;
}

export interface GatewayProbeState {
  readonly status: GatewayConnectionStatus;
  readonly wsUrl: string;
  readonly detail: string;
  readonly frame: PlwsFrameSummary | null;
  readonly snap: SessionStatusSnapshot | null;
}

function parseStatus(raw: unknown): SessionStatusSnapshot | null {
  const d = raw && typeof raw === "object" ? (raw as Record<string, unknown>)["data"] : null;
  if (!d || typeof d !== "object") return null;
  const r = d as Record<string, unknown>;
  if (typeof r["state_sha256_hex"] !== "string" || typeof r["tick_index"] !== "number") return null;
  return {
    tick: r["tick_index"],
    sha: r["state_sha256_hex"],
    tracks: typeof r["visible_track_count"] === "number" ? r["visible_track_count"] : 0,
    truth: typeof r["truth_entity_count"] === "number" ? r["truth_entity_count"] : null,
  };
}

export function openGatewayLiveProbe(
  rawBaseUrl: string,
  runId: string,
  role: SessionRoleName,
  onUpdate: (next: (prev: GatewayProbeState) => GatewayProbeState) => void
): () => void {
  const ep = resolveGatewayEndpoints(rawBaseUrl, runId, role);
  if (!ep) {
    onUpdate((p) => ({ ...p, status: "OFFLINE", wsUrl: "invalid", detail: "Invalid URL." }));
    return () => {};
  }

  let dead = false;
  let ws: WebSocket | null = null;
  const ctrl = new AbortController();
  const timer = globalThis.setTimeout(() => ctrl.abort(), 3500);
  const pol = ROLE_POLICIES[role];

  onUpdate((p) => ({ ...p, status: "PROBING", wsUrl: ep.ws, detail: `Probing ${ep.status}...` }));

  void Promise.all([
    fetch(ep.health, { signal: ctrl.signal }),
    fetch(ep.status, { signal: ctrl.signal }),
  ])
    .then(async ([hRes, sRes]) => {
      if (dead) return;
      if (!hRes.ok || !sRes.ok) throw new Error("bad status");
      const snap = parseStatus(await sRes.json());
      if (dead) return;
      onUpdate((p) => ({ ...p, status: "ONLINE", snap }));

      ws = new WebSocket(ep.ws);
      ws.binaryType = "arraybuffer";
      ws.onmessage = (ev: MessageEvent) => {
        if (dead || !(ev.data instanceof ArrayBuffer)) return;
        const f = inspectPlwsFrame(ev.data, role === "WhiteCellAdjudicator", pol.faction);
        onUpdate((p) => ({
          ...p,
          status: "ONLINE",
          detail: f.valid ? `Verified PLWS frame (${f.bytes} B, ${f.mode})` : `Bad magic ${f.magic}`,
          frame: f,
        }));
      };
      ws.onerror = () => {
        if (!dead) onUpdate((p) => ({ ...p, status: "OFFLINE", detail: "WS closed." }));
      };
    })
    .catch(() => {
      if (!dead) {
        onUpdate((p) => ({ ...p, status: "OFFLINE", wsUrl: ep.ws, detail: "Gateway offline; local COP active." }));
      }
    });

  return () => {
    dead = true;
    globalThis.clearTimeout(timer);
    ctrl.abort();
    if (ws) {
      ws.onmessage = null;
      ws.onerror = null;
      if (ws.readyState === WebSocket.OPEN || ws.readyState === WebSocket.CONNECTING) ws.close();
      ws = null;
    }
  };
}
