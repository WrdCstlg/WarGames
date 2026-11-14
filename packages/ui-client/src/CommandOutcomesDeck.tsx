import React from "react";
import { fmtPct, type CampaignResultsSummary } from "./campaignResultsModel.js";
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
  readonly stageTab: "MAP" | "RESULTS";
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
  readonly summary: CampaignResultsSummary | null;
  readonly repVerify: ReplicationVerifyRespDto | null;
  readonly unfoldHistory: readonly UnfoldTickSample[];
  readonly onToggleResultsView: () => void;
  readonly onValidate: () => void;
  readonly onOpenOutcomesModal: () => void;
  readonly onOpenSourcesDrawer: () => void;
  readonly onOpenInjectsModal: () => void;
  readonly onExportAar: () => void;
  readonly onExportSweepCsv: () => void;
  readonly onExportRepPkg: () => void;
  readonly onVerifyReplay: () => void;
}

export function CommandOutcomesDeck(p: CommandOutcomesDeckProps): React.JSX.Element {
  const sw = p.run?.sweep_report ?? null;
  const det = sw?.deterrence_summary ?? null;
  const s = p.summary;
  const latest = p.unfoldHistory[p.unfoldHistory.length - 1] ?? null;
  const totalHulls = latest ? Math.max(1, latest.sideAHulls + latest.sideBHulls) : 1;
  const sideARatioPct = latest ? Math.round((latest.sideAHulls / totalHulls) * 100) : 50;
  const isCore = (p.run?.theater_posture ?? p.resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";
  const bestRdm = sw?.rdm_regret_table ? [...sw.rdm_regret_table].sort((a, b) => a.max_regret - b.max_regret)[0] ?? null : null;

  return (
    <aside className="wg-cmd-rail wg-cmd-intel" aria-label="Campaign outcome, victory odds, force losses, and telemetry">
      <section className="wg-box wg-outcome-hero-box" aria-labelledby="wg-cmd-mc">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-mc" className="wg-card-title">Victory odds &amp; outcome</span>
          {s && (
            <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onToggleResultsView}>
              {p.stageTab === "RESULTS" ? "Back to map" : "Open full results"}
            </button>
          )}
        </div>
        {s && sw ? (
          <>
            <div className={`wg-verdict-mini wg-verdict-${s.headlineTone}`}>
              <strong>{s.headlineTitle}</strong>
              <span>{s.powerRatioLabel} | {s.exchangeRatioLabel}</span>
            </div>
            <div className="wg-prob-rows">
              <div className="wg-prob-row">
                <div className="wg-kv"><span><strong style={{ color: "#7dd3fc" }}>Side A victory / advantage</strong></span><strong className="wg-mono">{fmtPct(s.sideAVictoryProb)}</strong></div>
                <div className="wg-bar-track"><div className="wg-ratio-a" style={{ width: `${Math.round(s.sideAVictoryProb * 100)}%` }} /></div>
              </div>
              <div className="wg-prob-row">
                <div className="wg-kv"><span>Operational stalemate</span><strong className="wg-mono">{fmtPct(s.stalemateProb)}</strong></div>
                <div className="wg-bar-track"><div className="wg-tri-s" style={{ height: "100%", width: `${Math.round(s.stalemateProb * 100)}%` }} /></div>
              </div>
              <div className="wg-prob-row">
                <div className="wg-kv"><span><strong style={{ color: "#fca5a5" }}>Side B victory / advantage</strong></span><strong className="wg-mono">{fmtPct(s.sideBVictoryProb)}</strong></div>
                <div className="wg-bar-track"><div className="wg-ratio-b" style={{ width: `${Math.round(s.sideBVictoryProb * 100)}%` }} /></div>
              </div>
            </div>
            <div className="wg-kv">
              <span>Escalation standoff risk: <strong className="wg-mono" style={{ color: s.escalationStandoffProb >= 0.25 ? "#fde68a" : "#86efac" }}>{fmtPct(s.escalationStandoffProb)}</strong></span>
              <button type="button" className="wg-btn-xs" onClick={p.onOpenOutcomesModal}>RDM &amp; tornado...</button>
            </div>
            {bestRdm && <div className="wg-muted">Recommended posture: <strong>{bestRdm.strategy_id.replace(/_/g, " ")}</strong> ({sw.run_count} Monte Carlo runs)</div>}
          </>
        ) : (
          <div className="wg-muted">
            Press <strong>Launch simulation</strong> or <strong>Fast-forward</strong> to see Side A vs Side B victory probabilities, stalemate odds, and escalation risk.
          </div>
        )}
      </section>

      <section className="wg-box" aria-labelledby="wg-unfold-hdr">
        <div className="wg-sec-hdr">
          <span id="wg-unfold-hdr" className="wg-card-title">Force losses &amp; live attrition</span>
          <span className="wg-clock wg-mono">{latest ? `Tick ${latest.tick}` : "Standby"}</span>
        </div>
        {s && (
          <table className="wg-tbl">
            <caption>Committed forces, expected median campaign losses, and surviving units</caption>
            <thead>
              <tr>
                <th scope="col">Coalition</th>
                <th scope="col">Committed</th>
                <th scope="col">Est. loss (P50)</th>
                <th scope="col">Surviving</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td><strong style={{ color: "#7dd3fc" }}>Side A</strong></td>
                <td className="wg-mono">{s.sideA.committedUnits.toLocaleString()}</td>
                <td className="wg-mono wg-red">-{s.sideA.lossP50Units.toLocaleString()} ({fmtPct(s.sideA.lossP50Pct)})</td>
                <td className="wg-mono">{s.sideA.survivingP50Units.toLocaleString()}</td>
              </tr>
              <tr>
                <td><strong style={{ color: "#fca5a5" }}>Side B</strong></td>
                <td className="wg-mono">{s.sideB.committedUnits.toLocaleString()}</td>
                <td className="wg-mono wg-red">-{s.sideB.lossP50Units.toLocaleString()} ({fmtPct(s.sideB.lossP50Pct)})</td>
                <td className="wg-mono">{s.sideB.survivingP50Units.toLocaleString()}</td>
              </tr>
            </tbody>
          </table>
        )}
        {latest ? (
          <>
            <div className="wg-kv">
              <strong style={{ color: "#7dd3fc" }}>
                Live Side A: {latest.sideAHulls}{s?.sideA.liveLostHulls !== null && s?.sideA.liveLostHulls !== undefined ? ` (-${s.sideA.liveLostHulls} lost)` : ""}
              </strong>
              {p.role === "WhiteCellAdjudicator" ? (
                <strong style={{ color: "#fca5a5" }}>
                  Live Side B: {latest.sideBHulls}{s?.sideB.liveLostHulls !== null && s?.sideB.liveLostHulls !== undefined ? ` (-${s.sideB.liveLostHulls} lost)` : ""}
                </strong>
              ) : (
                <span className="wg-muted">Fog-of-war ({p.role})</span>
              )}
            </div>
            {p.role === "WhiteCellAdjudicator" && (
              <div className="wg-ratio-bar" aria-label="Surviving Hull Force Balance">
                <div className="wg-ratio-a" style={{ width: `${sideARatioPct}%` }} />
                <div className="wg-ratio-b" style={{ width: `${100 - sideARatioPct}%` }} />
              </div>
            )}
            <div className="wg-metrics">
              <span>Live hull losses: <strong className="wg-mono">{latest.ownLosses}</strong></span>
              <span>Confirmed kills: <strong className="wg-mono">{latest.confirmedKills}</strong></span>
              <span>Readiness: <strong className="wg-mono">{latest.meanReadiness.toFixed(0)}%</strong></span>
            </div>
          </>
        ) : (
          !s && <div className="wg-muted">Expected platform casualties (by branch and country) and live combat hull losses appear here upon launch.</div>
        )}
      </section>

      <section
        className={`${isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"}${p.rosterIncomplete ? " wg-dimmed" : ""}`}
        aria-label="Theater posture and nuclear deterrence thresholds"
      >
        <div className="wg-sec-hdr" style={{ marginBottom: 2 }}>
          <span className="wg-card-title">Theater posture &amp; deterrence</span>
          <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "Core region" : "Periphery"}</span>
        </div>
        <div className="wg-muted">
          {p.rosterIncomplete
            ? "Paused until both sides have at least one country."
            : (p.run?.posture_rationale ?? p.resolvedPosture?.rationale ?? "Resolving theater posture...")}
        </div>
        {det && (
          <div className="wg-metrics">
            <span>Side A threshold: {det.side_a_nuclear_backed ? `Nuclear (${fmtPct(det.side_a_existential_threshold)})` : "Conventional"}</span>
            <span>Side B threshold: {det.side_b_nuclear_backed ? `Nuclear (${fmtPct(det.side_b_existential_threshold)})` : "Conventional"}</span>
          </div>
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
