import React, { useCallback, useEffect, useMemo, useState } from "react";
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
  STANDALONE_GATEWAY_URL,
  openGatewayLiveProbe,
  type GatewayProbeState,
  type SessionRoleName,
} from "./GatewayClient.js";
import { TrackTable, getVisibleRosterForRole, type TacticalTrackEntry } from "./TrackTable.js";
import { OrderConsole } from "./OrderConsole.js";
import { TheaterMap } from "./TheaterMap.js";
import { buildOrderTemplate, extractOrderOverlay } from "./cbmlValidation.js";

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const [role, setRole] = useState<SessionRoleName>("BlueCommand");
  const [scaleTier, setScaleTier] = useState<ScaleTierName>("Operational");
  const [draftUrl, setDraftUrl] = useState<string>(DEFAULT_GATEWAY_URL);
  const [liveUrl, setLiveUrl] = useState<string>(DEFAULT_GATEWAY_URL);
  const [cycle, setCycle] = useState<number>(0);
  const [resetSig, setResetSig] = useState<number>(0);
  const [selected, setSelected] = useState<TacticalTrackEntry>(() => {
    const first = getVisibleRosterForRole("BlueCommand")[0];
    if (!first) throw new Error("Missing roster");
    return first;
  });
  const [draftJson, setDraftJson] = useState<string>(() =>
    JSON.stringify(buildOrderTemplate("MoveOrder", "BlueCommand", selected, 1), null, 2)
  );
  const [probe, setProbe] = useState<GatewayProbeState>({
    status: "PROBING",
    wsUrl: `ws://127.0.0.1:18088/ws/sim/${DEFAULT_RUN_ID}?role=BlueCommand`,
    detail: "Probing Cloud Gateway...",
    frame: null,
    snap: null,
  });

  useEffect(() => {
    const list = getVisibleRosterForRole(role);
    if (!list.some((t) => t.id === selected.id) && list[0]) setSelected(list[0]);
  }, [role, selected.id]);

  useEffect(
    () => openGatewayLiveProbe(liveUrl, DEFAULT_RUN_ID, role, setProbe),
    [liveUrl, role, cycle]
  );

  useEffect(() => {
    const onKey = (ev: KeyboardEvent): void => {
      if (ev.key === "Escape") {
        setDraftUrl(liveUrl);
        setResetSig((n) => n + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [liveUrl]);

  const refresh = useCallback(() => setCycle((n) => n + 1), []);
  const resetAll = (): void => {
    setRole("BlueCommand");
    setScaleTier("Operational");
    setDraftUrl(DEFAULT_GATEWAY_URL);
    setLiveUrl(DEFAULT_GATEWAY_URL);
    setResetSig((n) => n + 1);
    setCycle((n) => n + 1);
  };

  const pol = ROLE_POLICIES[role];
  const f = probe.frame;
  const s = probe.snap;
  const overlay = useMemo(() => extractOrderOverlay(draftJson), [draftJson]);
  const badge =
    probe.status === "ONLINE" ? "c4-badge c4-badge-ok"
      : probe.status === "PROBING" ? "c4-badge c4-badge-warn" : "c4-badge c4-badge-err";

  return (
    <main className="c4-shell">
      <header className="c4-header">
        <div>
          <h1 className="c4-title">PROJECT POLEMOS // C4ISR TACTICAL CONSOLE</h1>
          <div className="c4-sub">4-Ring Deterministic Shell (Vincenty + ChaCha8Rng + SL-13 FoW)</div>
        </div>
        <div className="c4-row-center c4-mt0">
          <span className="c4-badge c4-badge-ok">2525E: {symOk ? "PASS" : "FAIL"}</span>
          <button type="button" className="c4-btn" onClick={resetAll}>Reset (Esc)</button>
        </div>
      </header>

      <section className="c4-card" aria-labelledby="gw-h">
        <div className="c4-split">
          <h2 id="gw-h" className="c4-h2">Cloud Gateway Wire Link (/healthz + /api/v1/status + PLWS WS)</h2>
          <span className={badge}>{probe.status}</span>
        </div>
        <div className="c4-row">
          <div className="c4-field">
            <label className="c4-label" htmlFor="gw-in">Gateway Origin</label>
            <input id="gw-in" className="c4-input" type="url" value={draftUrl} onChange={(e) => setDraftUrl(e.target.value)} />
          </div>
          <button type="button" className="c4-btn c4-btn-primary" onClick={() => { setLiveUrl(draftUrl); refresh(); }}>
            Reconnect
          </button>
          <button type="button" className="c4-btn" onClick={() => { setDraftUrl(DEFAULT_GATEWAY_URL); setLiveUrl(DEFAULT_GATEWAY_URL); refresh(); }}>
            :18088
          </button>
          <button type="button" className="c4-btn" onClick={() => { setDraftUrl(STANDALONE_GATEWAY_URL); setLiveUrl(STANDALONE_GATEWAY_URL); refresh(); }}>
            :8080
          </button>
        </div>
        <div className="c4-kv" role="status" aria-live="polite">
          <span>PLWS: {f ? `${f.magic} (${f.valid ? "VALID" : "ERR"})` : "n/a"}</span>
          <span>Wire: {f ? `${f.bytes} B` : "0 B"}</span>
          <span>Tick: {s ? s.tick : f ? f.tick : 0}</span>
          <span>Wire Tracks: {f ? f.tracks : 0}</span>
          <span>Wire Truth: {f?.truth != null ? `${f.truth} units` : "OMITTED (SL-13)"}</span>
          <span>SL-13: {f ? (f.sl13Ok ? "VERIFIED" : "ALERT") : "ENFORCED"}</span>
        </div>
        <div className={probe.status === "OFFLINE" ? "c4-banner c4-banner-warn" : "c4-banner"}>{probe.detail}</div>
      </section>

      <section className="c4-card" aria-labelledby="role-h">
        <div className="c4-row">
          <div className="c4-field">
            <label className="c4-label" htmlFor="role-sel">Session Role (RBAC Perceptual Fog-of-War Gate)</label>
            <select id="role-sel" className="c4-select" value={role} onChange={(e) => setRole(e.target.value as SessionRoleName)}>
              {SESSION_ROLES.map((r) => <option key={r} value={r}>{r} ({ROLE_POLICIES[r].mode})</option>)}
            </select>
          </div>
          <div className="c4-field">
            <label className="c4-label" htmlFor="tier-sel">Scale Tier (2525E Badge &amp; Solver Tier)</label>
            <select id="tier-sel" className="c4-select" value={scaleTier} onChange={(e) => setScaleTier(e.target.value as ScaleTierName)}>
              {SCALE_TIERS.map((t) => <option key={t} value={t}>{t}</option>)}
            </select>
          </div>
        </div>
        <div className="c4-banner">
          <strong>{pol.mode}:</strong> {pol.summary} | <strong>{scaleTier}:</strong> {SCALE_DESCRIPTIONS[scaleTier]}
        </div>
      </section>

      <TheaterMap role={role} scaleTier={scaleTier} selectedId={selected.id} onSelect={setSelected} overlay={overlay} snap={s} />

      <div className="c4-grid-two">
        <TrackTable role={role} scaleTier={scaleTier} selectedTrackId={selected.id} onSelectTrack={setSelected} resetSignal={resetSig} />
        <OrderConsole role={role} gatewayUrl={liveUrl} selectedTrack={selected} resetSignal={resetSig} onDraftChange={setDraftJson} onOrderAdjudicated={refresh} />
      </div>
    </main>
  );
}
