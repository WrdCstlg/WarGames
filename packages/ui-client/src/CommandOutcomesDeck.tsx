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
  readonly rosterIncomplete: boolean;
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
    <aside className="wg-cmd-rail wg-cmd-intel" aria-label="Battle telemetry, escalation risk, and campaign outcomes">
      <section className="wg-box" aria-labelledby="wg-unfold-hdr">
        <div className="wg-sec-hdr">
          <span id="wg-unfold-hdr" className="wg-card-title">Live battle telemetry</span>
          <span className="wg-clock wg-mono">{latest ? `Tick ${latest.tick}` : "Standby"}</span>
        </div>
        {latest ? (
          <>
            <div className="wg-kv">
              <strong style={{ color: "#7dd3fc" }}>Side A hulls: {latest.sideAHulls}</strong>
              {p.role === "WhiteCellAdjudicator" ? (
                <strong style={{ color: "#fca5a5" }}>Side B hulls: {latest.sideBHulls}</strong>
              ) : (
                <span className="wg-muted">Fog-of-war view ({p.role})</span>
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
              <caption>Tick-by-tick combat attrition log</caption>
              <thead>
                <tr>
                  <th scope="col">Tick</th>
                  <th scope="col">Side A</th>
                  <th scope="col">{p.role === "WhiteCellAdjudicator" ? "Side B" : "Losses"}</th>
                  <th scope="col">Kills</th>
                </tr>
              </thead>
              <tbody>
                {p.unfoldHistory.slice(-5).map((h) => (
                  <tr key={h.tick}>
                    <td className="wg-mono">T{h.tick}</td>
                    <td className="wg-mono">{h.sideAHulls}</td>
                    <td className="wg-mono">{p.role === "WhiteCellAdjudicator" ? h.sideBHulls : h.ownLosses}</td>
                    <td className="wg-mono"><strong>{h.confirmedKills}</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        ) : (
          <div className="wg-muted">
            Press <strong>Launch simulation</strong> to deploy both sides at <code className="wg-mono">T+0</code> and watch maneuvers, salvos, and attrition unfold.
          </div>
        )}
      </section>

      <section
        className={`${isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"}${p.rosterIncomplete ? " wg-dimmed" : ""}`}
        aria-label="Theater posture and sealift"
      >
        <div className="wg-sec-hdr" style={{ marginBottom: 2 }}>
          <span className="wg-card-title">
            Theater posture &amp; sealift <span className="wg-info-badge" title="Core security competition vs Periphery expeditionary lift cap (decision D-029)">(i)</span>
          </span>
          <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "Core region" : "Periphery"}</span>
        </div>
        <div className="wg-muted">
          {p.rosterIncomplete
            ? "Paused until both sides have at least one country (showing last valid posture)."
            : (p.run?.posture_rationale ?? p.resolvedPosture?.rationale ?? "Resolving theater posture...")}
        </div>
        {(p.run?.side_posture_diagnostics ?? []).length > 0 && (
          <details className="wg-details">
            <summary>Analyst sealift details</summary>
            {(p.run?.side_posture_diagnostics ?? []).map((d) => (
              <div key={d.side_id} className="wg-kv" style={{ marginTop: 3 }}>
                <span><strong>{d.side_id === "side_a" ? "Side A" : "Side B"}</strong> heavy ground: {d.post_cap_heavy_ground_units}/{d.pre_cap_heavy_ground_units}</span>
                <span>Lift cap: <strong>{d.expeditionary_lift_capacity}</strong></span>
              </div>
            ))}
          </details>
        )}
      </section>

      <section className="wg-box" aria-labelledby="wg-cmd-det">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-det" className="wg-card-title">
            Nuclear escalation risk <span className="wg-info-badge" title="RAND RR-3144 existential non-capitulation shadow, decision D-019">(i)</span>
          </span>
          {det && <span className="wg-pill">Standoff {pct(det.existential_standoff_probability)}</span>}
        </div>
        {det ? (
          <>
            <div className="wg-metrics">
              <span>Side A: {det.side_a_nuclear_backed ? "Nuclear-backed" : "Conventional"} ({pct(det.side_a_existential_threshold)})</span>
              <span>Side B: {det.side_b_nuclear_backed ? "Nuclear-backed" : "Conventional"} ({pct(det.side_b_existential_threshold)})</span>
              <span>Escalation index (mean / P90): <strong className="wg-mono">{det.mean_escalation_shadow_index.toFixed(2)} / {det.p90_escalation_shadow_index.toFixed(2)}</strong></span>
            </div>
            <div className="wg-muted">{det.deterrence_mechanism_note}</div>
          </>
        ) : (
          <div className="wg-muted">Existential escalation risk (conventional simulation only; nuclear use is hard-blocked) computes upon launch.</div>
        )}
      </section>

      <section className="wg-box" aria-labelledby="wg-cmd-mc">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-mc" className="wg-card-title">Campaign outcome probabilities</span>
          <button type="button" className="wg-btn-xs wg-chip-on" disabled={!p.run} onClick={p.onOpenOutcomesModal}>Full RDM...</button>
        </div>
        {sw && p.run ? (
          <>
            <table className="wg-tbl">
              <caption>Outcome distribution across {sw.run_count} Monte Carlo trials</caption>
              <thead>
                <tr>
                  <th scope="col">Outcome regime</th>
                  <th scope="col">Prob.</th>
                  <th scope="col">Share</th>
                </tr>
              </thead>
              <tbody>
                {Object.entries(sw.regime_probabilities).map(([reg, prob]) => (
                  <tr key={reg}>
                    <td>{reg.replace(/([A-Z])/g, " $1").trim()}</td>
                    <td className="wg-mono"><strong>{pct(prob)}</strong></td>
                    <td><div className="wg-bar-track"><div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(prob * 100))}%` }} /></div></td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="wg-metrics">
              <span>Side A loss P50: <strong className="wg-mono">{pct(sw.side_a_loss_ratio_p10_p50_p90[1])}</strong></span>
              <span>Side B loss P50: <strong className="wg-mono">{pct(sw.side_b_loss_ratio_p10_p50_p90[1])}</strong></span>
              {sw.tornado_bars[0] && <span>Top driver: <strong>{sw.tornado_bars[0].parameter_name}</strong></span>}
              {bestRdm && <span>Lowest-regret posture: <strong>{bestRdm.strategy_id}</strong></span>}
            </div>
          </>
        ) : (
          <div className="wg-muted">Exploratory probability distributions (never a single winner verdict) populate upon launch.</div>
        )}
      </section>

      <section className="wg-box" aria-label="Sources, seminar injects, and replication">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Sources, injects &amp; exports</span>
          {p.validation && <span className="wg-pill-ok">{p.validation.total_allocated_units} ready units</span>}
        </div>
        <div className="wg-btn-strip" style={{ marginTop: 0 }}>
          <button type="button" className="wg-btn-xs" disabled={p.busy || p.rosterIncomplete} onClick={p.onValidate}>Check force conservation</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenSourcesDrawer}>16 OSINT sources</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenInjectsModal}>Seminar injects &amp; CSV</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportAar}>AAR (.md)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportSweepCsv}>Sweep (.csv)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportRepPkg}>Replication (.json)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onVerifyReplay}>
            {p.repVerify ? (p.repVerify.bit_identical ? "Replay: bit-exact" : "Replay: diff") : "Verify replay"}
          </button>
        </div>
      </section>
    </aside>
  );
}
