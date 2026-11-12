import React, { useEffect, useMemo, useState } from "react";
import type { ScaleTierName } from "@polemos/schemas";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import {
  DEFAULT_GATEWAY_URL,
  DEFAULT_RUN_ID,
  ROLE_POLICIES,
  SCALE_DESCRIPTIONS,
  SCALE_TIERS,
  SESSION_ROLES,
  openGatewayLiveProbe,
  type GatewayProbeState,
  type SessionRoleName,
} from "./GatewayClient.js";
import {
  TrackTable,
  getVisibleRosterForRole,
  type TacticalTrackEntry,
} from "./TrackTable.js";
import { OrderConsole } from "./OrderConsole.js";

export function App(): React.JSX.Element {
  const symbologySelfCheckOk = useMemo(() => verifySymbologyInvariants(), []);
  const [role, setRole] = useState<SessionRoleName>("BlueCommand");
  const [scaleTier, setScaleTier] = useState<ScaleTierName>("Operational");
  const [gatewayDraftUrl, setGatewayDraftUrl] = useState<string>(DEFAULT_GATEWAY_URL);
  const [activeGatewayUrl, setActiveGatewayUrl] = useState<string>(DEFAULT_GATEWAY_URL);
  const [probeCycle, setProbeCycle] = useState<number>(0);
  const [resetSignal, setResetSignal] = useState<number>(0);
  const [selectedTrack, setSelectedTrack] = useState<TacticalTrackEntry>(() => {
    const initial = getVisibleRosterForRole("BlueCommand")[0];
    if (!initial) throw new Error("Missing default tactical roster");
    return initial;
  });
  const [probeState, setProbeState] = useState<GatewayProbeState>({
    status: "PROBING",
    healthCheckOk: false,
    wsEndpoint: `ws://127.0.0.1:8080/ws/sim/${DEFAULT_RUN_ID}?role=BlueCommand`,
    detail: "Initializing Cloud Gateway probe...",
    latestFrame: null,
  });

  useEffect(() => {
    const roster = getVisibleRosterForRole(role);
    if (!roster.some((item) => item.id === selectedTrack.id) && roster[0]) {
      setSelectedTrack(roster[0]);
    }
  }, [role, selectedTrack.id]);

  useEffect(
    () => openGatewayLiveProbe(activeGatewayUrl, DEFAULT_RUN_ID, role, setProbeState),
    [activeGatewayUrl, role, probeCycle]
  );

  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.key === "Escape") {
        setGatewayDraftUrl(activeGatewayUrl);
        setResetSignal((n) => n + 1);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeGatewayUrl]);

  const handleResetWorkspace = (): void => {
    setRole("BlueCommand");
    setScaleTier("Operational");
    setGatewayDraftUrl(DEFAULT_GATEWAY_URL);
    setActiveGatewayUrl(DEFAULT_GATEWAY_URL);
    setResetSignal((n) => n + 1);
    setProbeCycle((n) => n + 1);
  };

  const rolePolicy = ROLE_POLICIES[role];
  const frame = probeState.latestFrame;
  const connBadgeClass =
    probeState.status === "ONLINE"
      ? "c4-badge c4-badge-ok"
      : probeState.status === "PROBING"
        ? "c4-badge c4-badge-warn"
        : "c4-badge c4-badge-err";

  return (
    <main className="c4-shell">
      <header className="c4-header">
        <div>
          <h1 className="c4-title">PROJECT POLEMOS // C4ISR TACTICAL OPERATIONS CONSOLE</h1>
          <div className="c4-sub">
            Multi-Scale Deterministic Wargame Shell | Press Esc to revert unsaved draft edits
          </div>
        </div>
        <div className="c4-row-center">
          <span className="c4-badge c4-badge-ok">
            2525E Self-Test: {symbologySelfCheckOk ? "PASS" : "FAIL"}
          </span>
          <button type="button" className="c4-btn" onClick={handleResetWorkspace}>
            Reset Console (Esc)
          </button>
        </div>
      </header>

      <section className="c4-card" aria-labelledby="gateway-bar-heading">
        <div className="c4-split">
          <h2 id="gateway-bar-heading" className="c4-h2">
            Cloud Gateway Live Wire Link (/healthz + Binary PLWS WebSocket)
          </h2>
          <span className={connBadgeClass}>{probeState.status}</span>
        </div>
        <div className="c4-row" style={{ marginTop: "0.5rem" }}>
          <div className="c4-field">
            <label className="c4-label" htmlFor="gateway-url-input">
              Gateway Origin (default {DEFAULT_GATEWAY_URL})
            </label>
            <input
              id="gateway-url-input"
              className="c4-input"
              type="url"
              value={gatewayDraftUrl}
              onChange={(e) => setGatewayDraftUrl(e.target.value)}
            />
          </div>
          <button
            type="button"
            className="c4-btn c4-btn-primary"
            onClick={() => {
              setActiveGatewayUrl(gatewayDraftUrl);
              setProbeCycle((n) => n + 1);
            }}
          >
            Probe / Reconnect
          </button>
          <button
            type="button"
            className="c4-btn"
            onClick={() => {
              setGatewayDraftUrl(DEFAULT_GATEWAY_URL);
              setActiveGatewayUrl(DEFAULT_GATEWAY_URL);
              setProbeCycle((n) => n + 1);
            }}
          >
            Use 127.0.0.1:8080
          </button>
        </div>
        <div className="c4-kv" role="status" aria-live="polite">
          <span>WS: {probeState.wsEndpoint}</span>
          <span>PLWS Magic: {frame ? `${frame.magic} (${frame.magicValid ? "VALID" : "MISMATCH"})` : "n/a"}</span>
          <span>Bytes: {frame ? `${frame.byteLength} B` : "0 B"}</span>
          <span>Tick: {frame ? frame.tickIndex : "local"}</span>
          <span>Filter: {frame ? frame.wireFilterMode : rolePolicy.filterMode}</span>
          <span>SL-13 Wire: {frame ? (frame.fowWireCompliant ? "VERIFIED" : "ALERT") : "ENFORCED"}</span>
        </div>
        <div className={probeState.status === "OFFLINE" ? "c4-banner c4-banner-warn" : "c4-banner"}>
          {probeState.detail}
        </div>
      </section>

      <section className="c4-card" aria-labelledby="fow-scale-heading">
        <h2 id="fow-scale-heading" className="c4-h2">
          Session Role Fog-of-War &amp; Multi-Scale Resolution
        </h2>
        <div className="c4-row" style={{ marginTop: "0.5rem" }}>
          <div className="c4-field">
            <label className="c4-label" htmlFor="session-role-select">
              Session Role (RBAC Perceptual Gate)
            </label>
            <select
              id="session-role-select"
              className="c4-select"
              value={role}
              onChange={(e) => setRole(e.target.value as SessionRoleName)}
            >
              {SESSION_ROLES.map((r) => (
                <option key={r} value={r}>
                  {r} ({ROLE_POLICIES[r].filterMode})
                </option>
              ))}
            </select>
          </div>
          <div className="c4-field">
            <label className="c4-label" htmlFor="scale-tier-select">
              Scale Tier (2525E Badge &amp; Solver Tier)
            </label>
            <select
              id="scale-tier-select"
              className="c4-select"
              value={scaleTier}
              onChange={(e) => setScaleTier(e.target.value as ScaleTierName)}
            >
              {SCALE_TIERS.map((tier) => (
                <option key={tier} value={tier}>
                  {tier}
                </option>
              ))}
            </select>
          </div>
        </div>
        <div className="c4-banner">
          <div>
            <strong>{rolePolicy.filterMode}:</strong> {rolePolicy.ruleSummary}
          </div>
          <div>
            <strong>{scaleTier}:</strong> {SCALE_DESCRIPTIONS[scaleTier]}
          </div>
        </div>
      </section>

      <div className="c4-grid-two">
        <TrackTable
          role={role}
          scaleTier={scaleTier}
          selectedTrackId={selectedTrack.id}
          onSelectTrack={setSelectedTrack}
          resetSignal={resetSignal}
        />
        <OrderConsole
          role={role}
          gatewayUrl={activeGatewayUrl}
          selectedTrack={selectedTrack}
          resetSignal={resetSignal}
        />
      </div>
    </main>
  );
}
