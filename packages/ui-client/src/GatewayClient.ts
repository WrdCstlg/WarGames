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

export const DEFAULT_GATEWAY_URL = "http://127.0.0.1:8080";
export const DEFAULT_RUN_ID = "cloud-theater-01";
export const SESSION_ROLES: readonly SessionRoleName[] = [
  "BlueCommand",
  "RedCommand",
  "GreenNeutral",
  "WhiteCellAdjudicator",
];
export const SCALE_TIERS: readonly ScaleTierName[] = ["Tactical", "Operational", "Strategic"];

export interface RolePolicyDescriptor {
  readonly role: SessionRoleName;
  readonly viewerFactionId: number;
  readonly filterMode: PerceptualFilterModeName;
  readonly canIssueOrders: boolean;
  readonly ruleSummary: string;
}

export const ROLE_POLICIES: Readonly<Record<SessionRoleName, RolePolicyDescriptor>> = {
  BlueCommand: {
    role: "BlueCommand",
    viewerFactionId: 1,
    filterMode: "FactionSensorFiltered",
    canIssueOrders: true,
    ruleSummary:
      "Faction 1 sensor-filtered C2: receives Blue C2 reports and Blue sensor tracks only; opposing ground truth is stripped server-side.",
  },
  RedCommand: {
    role: "RedCommand",
    viewerFactionId: 2,
    filterMode: "FactionSensorFiltered",
    canIssueOrders: true,
    ruleSummary:
      "Faction 2 sensor-filtered C2: receives Red C2 reports and Red sensor tracks only; opposing ground truth is stripped on wire.",
  },
  GreenNeutral: {
    role: "GreenNeutral",
    viewerFactionId: 3,
    filterMode: "FactionSensorFiltered",
    canIssueOrders: false,
    ruleSummary:
      "Faction 3 observer: sensor-filtered contacts only; order submission is blocked by RBAC (HTTP 403).",
  },
  WhiteCellAdjudicator: {
    role: "WhiteCellAdjudicator",
    viewerFactionId: 0,
    filterMode: "WhiteCellGroundTruth",
    canIssueOrders: true,
    ruleSummary:
      "Exercise control adjudicator: authorized for full multi-faction verification and PLWS telemetry audit.",
  },
};

export const SCALE_DESCRIPTIONS: Readonly<Record<ScaleTierName, string>> = {
  Tactical: "Meter-level WGS-84 LOS and discrete Hughes salvo adjudication.",
  Operational: "Battalion/Brigade geodesic maneuver and RK4 Lanchester attrition.",
  Strategic: "Theater logistics, industrial capacity, and orbital/maritime posture.",
};

export interface GatewayProbeState {
  readonly status: GatewayConnectionStatus;
  readonly healthCheckOk: boolean;
  readonly wsEndpoint: string;
  readonly detail: string;
  readonly latestFrame: PlwsFrameSummary | null;
}

export function openGatewayLiveProbe(
  rawBaseUrl: string,
  runId: string,
  role: SessionRoleName,
  onUpdate: (next: (prev: GatewayProbeState) => GatewayProbeState) => void
): () => void {
  const endpoints = resolveGatewayEndpoints(rawBaseUrl, runId, role);
  if (!endpoints) {
    onUpdate((prev) => ({
      status: "OFFLINE",
      healthCheckOk: false,
      wsEndpoint: "invalid-url",
      detail: "Invalid gateway URL (use http:// or https://). Local tactical tracks preserved.",
      latestFrame: prev.latestFrame,
    }));
    return () => {};
  }

  let disposed = false;
  let socket: WebSocket | null = null;
  const abortCtrl = new AbortController();
  const timeoutId = globalThis.setTimeout(() => abortCtrl.abort(), 3500);
  const policy = ROLE_POLICIES[role];

  onUpdate((prev) => ({
    status: "PROBING",
    healthCheckOk: prev.healthCheckOk,
    wsEndpoint: endpoints.wsUrl,
    detail: `Probing ${endpoints.healthUrl} and opening PLWS stream...`,
    latestFrame: prev.latestFrame,
  }));

  void fetch(endpoints.healthUrl, { signal: abortCtrl.signal })
    .then((res) => {
      if (disposed) return;
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      socket = new WebSocket(endpoints.wsUrl);
      socket.binaryType = "arraybuffer";
      socket.onopen = () => {
        if (!disposed) {
          onUpdate((prev) => ({ ...prev, status: "ONLINE", healthCheckOk: true }));
        }
      };
      socket.onmessage = (ev: MessageEvent) => {
        if (disposed || !(ev.data instanceof ArrayBuffer)) return;
        const summary = inspectPlwsFrame(
          ev.data,
          role === "WhiteCellAdjudicator",
          policy.viewerFactionId
        );
        onUpdate(() => ({
          status: "ONLINE",
          healthCheckOk: true,
          wsEndpoint: endpoints.wsUrl,
          detail: summary.magicValid
            ? `Verified PLWS frame (${summary.byteLength} B, ${summary.wireFilterMode})`
            : `Binary frame (${summary.byteLength} B, unexpected magic ${summary.magic})`,
          latestFrame: summary,
        }));
      };
      socket.onerror = () => {
        if (!disposed) {
          onUpdate((prev) => ({
            ...prev,
            status: "OFFLINE",
            detail: "WebSocket unreachable; local tactical tracks remain active.",
          }));
        }
      };
    })
    .catch(() => {
      if (!disposed) {
        onUpdate((prev) => ({
          status: "OFFLINE",
          healthCheckOk: false,
          wsEndpoint: endpoints.wsUrl,
          detail: "Gateway offline. Preserving last-known-good local tactical roster.",
          latestFrame: prev.latestFrame,
        }));
      }
    });

  return () => {
    disposed = true;
    globalThis.clearTimeout(timeoutId);
    abortCtrl.abort();
    if (socket) {
      socket.onopen = null;
      socket.onmessage = null;
      socket.onerror = null;
      socket.onclose = null;
      if (socket.readyState === WebSocket.OPEN || socket.readyState === WebSocket.CONNECTING) {
        socket.close();
      }
      socket = null;
    }
  };
}
