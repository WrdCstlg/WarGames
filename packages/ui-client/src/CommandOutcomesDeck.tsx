import React from "react";
import type {
  CoalitionRunRecordDto,
  ReplicationVerifyRespDto,
  ResolvedTheaterPostureRespDto,
  ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface UnfoldTickSample {
  readonly tick: number;
  readonly sideAHulls: number;
  readonly sideBHulls: number;
  readonly ownLosses: number;
  readonly confirmedKills: number;
  readonly meanReadiness: number;
}

export interface CommandOutcomesDeckProps {
  readonly role: SessionRoleName;
  readonly busy: boolean;
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
  readonly repVerify: ReplicationVerifyRespDto | null;
  readonly unfoldHistory: readonly UnfoldTickSample[];
  readonly onValidate: () => void;
  readonly onOpenOutcomesModal: () => void;
  readonly onOpenSourcesDrawer: () => void;
  readonly onOpenInjectsModal: () => void;
  readonly onExportAar: () => void;
  readonly onExportSweepCsv: () => void;
  readonly onExportRepPkg: () => void;
  readonly onVerifyReplay: () => void;
}

const pct = (v?: number) => `${((v ?? 0) * 100).toFixed(1)}%`;

export function CommandOutcomesDeck(p: CommandOutcomesDeckProps): React.JSX.Element {
  const sw = p.run?.sweep_report ?? null;
  const det = sw?.deterrence_summary ?? null;
  const latest = p.unfoldHistory[p.unfoldHistory.length - 1] ?? null;
  const totalHulls = latest ? Math.max(1, latest.sideAHulls + latest.sideBHulls) : 1;
  const sideARatioPct = latest ? Math.round((latest.sideAHulls / totalHulls) * 100) : 50;
  const isCore = (p.run?.theater_posture ?? p.resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";

  const bestRdm = sw?.rdm_regret_table
    ? [...sw.rdm_regret_table].sort((a, b) => a.max_regret - b.max_regret)[0] ?? null
    : null;

  return (
    <aside className="wg-cmd-rail wg-cmd-intel" aria-label="Live Unfolding Telemetry Deterrence and Campaign Outcomes">
      <section className="wg-box" aria-labelledby="wg-unfold-hdr">
        <div className="wg-sec-hdr">
          <span id="wg-unfold-hdr">LIVE BATTLE UNFOLDING TELEMETRY</span>
          <span className="wg-clock">{latest ? `TICK ${latest.tick}` : "STANDBY"}</span>
        </div>
        {latest ? (
          <>
            <div className="wg-kv">
              <strong style={{ color: "#7dd3fc" }}>[SIDE A] Hulls: {latest.sideAHulls}</strong>
              {p.role === "WhiteCellAdjudicator" ? (
                <strong style={{ color: "#fca5a5" }}>[SIDE B] Hulls: {latest.sideBHulls}</strong>
              ) : (
                <span className="wg-muted">Fog-of-War Active ({p.role})</span>
              )}
            </div>
            {p.role === "WhiteCellAdjudicator" && (
              <div className="wg-ratio-bar" aria-label="Surviving Hull Force Balance">
                <div className="wg-ratio-a" style={{ width: `${sideARatioPct}%` }} />
                <div className="wg-ratio-b" style={{ width: `${100 - sideARatioPct}%` }} />
              </div>
            )}
            <div className="wg-metrics">
              <span>Losses: <strong>{latest.ownLosses}</strong></span>
              <span>Kills: <strong>{latest.confirmedKills}</strong></span>
              <span>Readiness: <strong>{latest.meanReadiness.toFixed(0)}%</strong></span>
            </div>
            <table className="wg-tbl">
              <caption>Tick-by-tick combat unfolding attrition log</caption>
              <thead>
                <tr>
                  <th scope="col">Tick</th>
                  <th scope="col">[A] Hulls</th>
                  <th scope="col">{p.role === "WhiteCellAdjudicator" ? "[B] Hulls" : "Losses"}</th>
                  <th scope="col">Kills</th>
                </tr>
              </thead>
              <tbody>
                {p.unfoldHistory.slice(-5).map((h) => (
                  <tr key={h.tick}>
                    <td>T{h.tick}</td>
                    <td>{h.sideAHulls}</td>
                    <td>{p.role === "WhiteCellAdjudicator" ? h.sideBHulls : h.ownLosses}</td>
                    <td><strong>{h.confirmedKills}</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        ) : (
          <div className="wg-muted">
            Click <strong>LAUNCH &amp; UNFOLD SIMULATION</strong> to deploy both coalitions at <code>T+0</code> and track live tick-by-tick attrition, maneuvers, and salvos.
          </div>
        )}
      </section>

      <section className={isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"} aria-label="Posture and Lift Envelope">
        <div className="wg-sec-hdr" style={{ marginBottom: 2 }}>
          <span>POSTURE &amp; SEALIFT ENVELOPE (D-029)</span>
          <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "CORE" : "PERIPHERY"}</span>
        </div>
        <div className="wg-muted">{p.run?.posture_rationale ?? p.resolvedPosture?.rationale ?? "Resolving security competition..."}</div>
        {(p.run?.side_posture_diagnostics ?? []).map((d) => (
          <div key={d.side_id} className="wg-kv" style={{ marginTop: 3 }}>
            <span><strong>[{d.side_id.toUpperCase()}]</strong> Heavy: {d.post_cap_heavy_ground_units}/{d.pre_cap_heavy_ground_units}</span>
            <span>Lift Cap: <strong>{d.expeditionary_lift_capacity}</strong> | D-019: {d.homeland_deterrence_active ? "ON" : "SCOPED"}</span>
          </div>
        ))}
      </section>

      <section className="wg-box" aria-labelledby="wg-cmd-det">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-det">D-019 // NUCLEAR DETERRENCE SHADOW</span>
          {det && <span className="wg-pill">Standoff {pct(det.existential_standoff_probability)}</span>}
        </div>
        {det ? (
          <>
            <div className="wg-metrics">
              <span>[SIDE A]: {det.side_a_nuclear_backed ? "[NUC-BACKED]" : "[CONV]"} ({pct(det.side_a_existential_threshold)})</span>
              <span>[SIDE B]: {det.side_b_nuclear_backed ? "[NUC-BACKED]" : "[CONV]"} ({pct(det.side_b_existential_threshold)})</span>
              <span>Shadow Mean/P90: <strong>{det.mean_escalation_shadow_index.toFixed(2)} / {det.p90_escalation_shadow_index.toFixed(2)}</strong></span>
            </div>
            <div className="wg-muted">{det.deterrence_mechanism_note}</div>
          </>
        ) : (
          <div className="wg-muted">RAND RR-3144 existential non-capitulation shadow computes automatically upon launch.</div>
        )}
      </section>

      <section className="wg-box" aria-labelledby="wg-cmd-mc">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-mc">MONTE CARLO REGIMES &amp; RDM</span>
          <button type="button" className="wg-btn-xs wg-chip-on" disabled={!p.run} onClick={p.onOpenOutcomesModal}>Full RDM...</button>
        </div>
        {sw && p.run ? (
          <>
            <table className="wg-tbl">
              <caption>Exploratory outcome regime distribution (N = {sw.run_count})</caption>
              <thead>
                <tr>
                  <th scope="col">Outcome Regime</th>
                  <th scope="col">Prob</th>
                  <th scope="col">Share</th>
                </tr>
              </thead>
              <tbody>
                {Object.entries(sw.regime_probabilities).map(([reg, prob]) => (
                  <tr key={reg}>
                    <td><code>{reg.replace(/([A-Z])/g, " $1").trim()}</code></td>
                    <td><strong>{pct(prob)}</strong></td>
                    <td><div className="wg-bar-track"><div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(prob * 100))}%` }} /></div></td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="wg-metrics">
              <span>[A] Loss P50: <strong>{pct(sw.side_a_loss_ratio_p10_p50_p90[1])}</strong></span>
              <span>[B] Loss P50: <strong>{pct(sw.side_b_loss_ratio_p10_p50_p90[1])}</strong></span>
              {sw.tornado_bars[0] && <span>Top Driver: <strong>{sw.tornado_bars[0].parameter_name}</strong> ({sw.tornado_bars[0].swing_magnitude.toFixed(2)})</span>}
              {bestRdm && <span>Minimax RDM: <strong>{bestRdm.strategy_id}</strong> (Regret {bestRdm.max_regret.toFixed(2)})</span>}
            </div>
          </>
        ) : (
          <div className="wg-muted">Exploratory distributions (never a single winner verdict) populate on launch.</div>
        )}
      </section>

      <section className="wg-box" aria-label="Verification Sources and Exports">
        <div className="wg-sec-hdr">
          <span>MANAGEMENT &amp; REPLICATION TOOLS</span>
          {p.validation && <span className="wg-pill-ok">{p.validation.total_allocated_units} Units OK</span>}
        </div>
        <div className="wg-btn-strip" style={{ marginTop: 0 }}>
          <button type="button" className="wg-btn-xs" disabled={p.busy} onClick={p.onValidate}>Validate Conservation</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenSourcesDrawer}>16 OSINT Sources &amp; Balance</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenInjectsModal}>Classroom Injects &amp; Tier A</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportAar}>Export AAR (.md)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportSweepCsv}>Sweep (.csv)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportRepPkg}>Replication (.json)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onVerifyReplay}>
            {p.repVerify ? (p.repVerify.bit_identical ? "Replay: BIT-EXACT" : "Replay: DIFF") : "Verify Replay"}
          </button>
        </div>
      </section>
    </aside>
  );
}
