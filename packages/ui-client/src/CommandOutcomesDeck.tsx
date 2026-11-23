import React from "react";
import { fmtPct, type CampaignResultsSummary } from "./campaignResultsModel.js";
import type {
  CoalitionRunRecordDto,
  ReplicationVerifyRespDto,
  ResolvedTheaterPostureRespDto,
  ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import { describeOdds, fmtHPlus, plainLabel, sideHidden } from "./staffBriefModel.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface UnfoldTickSample {
  readonly tick: number;
  /** Simulated seconds since H-hour, or null when the gateway does not report elapsed time. */
  readonly elapsedS: number | null;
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
  readonly onOpenGuide: () => void;
  readonly onExportAar: () => void;
  readonly onExportSweepCsv: () => void;
  readonly onExportRepPkg: () => void;
  readonly onVerifyReplay: () => void;
}

export function CommandOutcomesDeck(p: CommandOutcomesDeckProps): React.JSX.Element {
  const det = p.run?.sweep_report.deterrence_summary ?? null;
  const s = p.summary;
  const latest = p.unfoldHistory[p.unfoldHistory.length - 1] ?? null;
  const shareA = latest ? Math.round((latest.sideAHulls / Math.max(1, latest.sideAHulls + latest.sideBHulls)) * 100) : 50;
  const isCore = (p.run?.theater_posture ?? p.resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";
  const white = p.role === "WhiteCellAdjudicator";
  const sees = [white || p.role === "BlueCommand", white || p.role === "RedCommand"];
  const odds: readonly (readonly [string, number, string])[] = s ? [
    [`${s.inputs.nameA} advantage`, s.pA, "wg-ratio-a"],
    ["Operational stalemate", s.pS, "wg-tri-s"],
    [`${s.inputs.nameB} advantage`, s.pB, "wg-ratio-b"],
    ["Nuclear-shadow standoff", s.pEsc, "wg-esc"],
  ] : [];
  const threshold = (backed: boolean, share: number): string =>
    backed ? `nuclear-backed, existential threshold ${fmtPct(share)} losses` : "conventional only";

  return (
    <aside className="wg-cmd-rail wg-cmd-intel" aria-label="Bottom line, playthrough status, posture and exports">
      <section className="wg-box wg-outcome-hero-box" aria-labelledby="wg-cmd-mc">
        <div className="wg-sec-hdr">
          <span id="wg-cmd-mc" className="wg-card-title">Bottom line</span>
          {s && (
            <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onToggleResultsView}>
              {p.stageTab === "RESULTS" ? "Back to map" : "Open full results"}
            </button>
          )}
        </div>
        {s ? (
          <>
            <p className={`wg-verdict-mini wg-verdict-${s.brief.tone}`}>{s.brief.bluf}</p>
            {odds.map(([label, prob, cls]) => (
              <div key={label} className="wg-prob-row">
                <div className="wg-kv">
                  <span>{label}</span>
                  <strong className="wg-mono">{describeOdds(prob, s.runCount).runs} of {s.runCount} runs</strong>
                </div>
                <div className="wg-bar-track"><div className={cls} style={{ width: `${Math.round(prob * 100)}%` }} /></div>
              </div>
            ))}
            <button type="button" className="wg-btn-xs" onClick={p.onOpenOutcomesModal}>Outcome detail and courses of action</button>
          </>
        ) : (
          <div className="wg-muted">
            Press <strong>Launch simulation</strong> or <strong>Fast-forward</strong>. The bottom line, outcome odds and force losses appear here.
          </div>
        )}
      </section>

      <section className="wg-box" aria-labelledby="wg-unfold-hdr">
        <div className="wg-sec-hdr">
          <span id="wg-unfold-hdr" className="wg-card-title">This playthrough</span>
          <span className="wg-clock wg-mono">
            {latest ? (latest.elapsedS !== null ? fmtHPlus(latest.elapsedS) : `Step ${latest.tick}`) : "Not started"}
          </span>
        </div>
        {latest ? (
          <>
            <div className="wg-kv">
              {[latest.sideAHulls, latest.sideBHulls].map((hulls, i) => (sees[i] ? (
                <strong key={i} className={i ? "wg-b" : "wg-a"}>Side {i ? "B" : "A"}: {hulls.toLocaleString()} platforms</strong>
              ) : (
                <span key={i} className="wg-muted">Side {i ? "B" : "A"} under fog of war</span>
              )))}
            </div>
            {white && (
              <div className="wg-ratio-bar" role="img" aria-label={`Surviving platforms: Side A ${shareA}%, Side B ${100 - shareA}%`}>
                <div className="wg-ratio-a" style={{ width: `${shareA}%` }} />
                <div className="wg-ratio-b" style={{ width: `${100 - shareA}%` }} />
              </div>
            )}
            <div className="wg-metrics">
              <span>Platforms lost: <strong className="wg-mono">{latest.ownLosses.toLocaleString()}</strong></span>
              <span title="Cumulative confirmed kills across the full playthrough">Confirmed kills: <strong className="wg-mono">{latest.confirmedKills.toLocaleString()}</strong></span>
              <span>Readiness: <strong className="wg-mono">{latest.meanReadiness.toFixed(0)}%</strong></span>
            </div>
            {s?.live && [s.live.side_a, s.live.side_b].map((sd, i) => !sideHidden(sd) && (
              <div key={sd.faction_id} className="wg-muted">
                <strong className={i ? "wg-b" : "wg-a"}>Side {i ? "B" : "A"}:</strong> {plainLabel(sd.active_doctrine)}; {plainLabel(sd.campaign_phase)}
              </div>
            ))}
          </>
        ) : (
          <div className="wg-muted">Platform losses, readiness and each side's doctrine appear here once the simulation is running.</div>
        )}
      </section>

      <section
        className={`${isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"}${p.rosterIncomplete ? " wg-dimmed" : ""}`}
        aria-label="Theater posture and nuclear deterrence thresholds"
      >
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Theater posture and deterrence</span>
          <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "Core region" : "Periphery"}</span>
        </div>
        <div className="wg-muted">
          {p.rosterIncomplete
            ? "Paused until both sides have at least one country."
            : (p.run?.posture_rationale ?? p.resolvedPosture?.rationale ?? "Resolving theater posture...")}
        </div>
        {det && (
          <>
            <div>Side A: {threshold(det.side_a_nuclear_backed, det.side_a_existential_threshold)}</div>
            <div>Side B: {threshold(det.side_b_nuclear_backed, det.side_b_existential_threshold)}</div>
          </>
        )}
      </section>

      <section className="wg-box" aria-label="Data sources, injects and exports">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Data, injects and exports</span>
          {p.validation && <span className="wg-pill-ok">{p.validation.total_allocated_units.toLocaleString()} platforms accounted for</span>}
        </div>
        <div className="wg-btn-strip">
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenGuide}>Reader's guide</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenSourcesDrawer}>Data sources</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenInjectsModal}>Injects and own data</button>
          <button type="button" className="wg-btn-xs" disabled={p.busy || p.rosterIncomplete} onClick={p.onValidate}>Check force accounting</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportAar}>After-action report</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportSweepCsv}>Results data (CSV)</button>
          {white && (
            <>
              <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportRepPkg}>Replication package</button>
              <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onVerifyReplay}>
                {p.repVerify ? (p.repVerify.bit_identical ? "Reproduced exactly" : "Did not reproduce") : "Verify reproducibility"}
              </button>
            </>
          )}
        </div>
      </section>
    </aside>
  );
}
