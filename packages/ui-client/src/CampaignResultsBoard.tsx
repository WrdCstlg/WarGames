import React from "react";
import { CampaignEnvelopeAndCoaPanel } from "./CampaignEnvelopeAndCoaPanel.js";
import type { CoaCompareRespDto, CoalitionRunRecordDto } from "./coalitionApi.js";
import { fmtPct, type CampaignResultsSummary, type SideLossSummary } from "./campaignResultsModel.js";
import { ForceStatePanel } from "./ForceStatePanel.js";
import { StaffBriefPanel } from "./StaffBriefPanel.js";
import { describeOdds, factorName, fmtHPlus, shareOf, sideHidden } from "./staffBriefModel.js";
import type { LiveSideDto } from "./wargameClient.js";

export interface CampaignResultsBoardProps {
  readonly run: CoalitionRunRecordDto | null;
  readonly pinnedRun: CoalitionRunRecordDto | null;
  readonly coaDiff: CoaCompareRespDto | null;
  readonly summary: CampaignResultsSummary | null;
  readonly onPinBaseline: () => void;
  readonly onComparePinned: () => void;
  readonly onSwitchToMap: () => void;
  readonly onOpenRdmModal: () => void;
  readonly onExportAar: () => void;
  readonly onOpenGuide: () => void;
  readonly onToast: (msg: string) => void;
}

/** Statistical estimate beside the observed playthrough, so the reader never mistakes one for the other. */
function sideLossCard(
  side: "A" | "B", s: SideLossSummary, runs: number, live: LiveSideDto | null, clock: string,
): React.JSX.Element {
  const platforms = (share: number): string => `${Math.round(s.committed * share).toLocaleString()} (${fmtPct(share)})`;
  return (
    <div className={side === "A" ? "wg-party-side wg-party-side-a" : "wg-party-side wg-party-side-b"}>
      <div className="wg-party-side-hdr">
        <div className="wg-controls">
          <span className={side === "A" ? "wg-glyph-a" : "wg-glyph-b"} aria-hidden="true">{side}</span>
          <strong>{s.label}</strong>
        </div>
        <span className="wg-pill wg-mono">{s.committed.toLocaleString()} platforms committed</span>
      </div>
      <div className="wg-res-loss-grid">
        <div className="wg-res-stat">
          <span className="wg-muted">Most likely loss, estimated from {runs} runs</span>
          <strong className="wg-mono">{platforms(s.q[1])}</strong>
          <span className="wg-muted">Favourable case {platforms(s.q[0])}, severe case {platforms(s.q[2])}</span>
        </div>
        <div className="wg-res-stat">
          <span className="wg-muted">Lost in this playthrough{clock && ` to ${clock}`}</span>
          {live && !sideHidden(live) ? (
            <>
              <strong className="wg-mono">{live.lost_hulls.toLocaleString()} ({shareOf(live.lost_hulls, live.initial_hulls)})</strong>
              <span className="wg-muted">{live.surviving_hulls.toLocaleString()} platforms remain</span>
            </>
          ) : (
            <strong>{live ? "Hidden by fog of war" : "Not reported"}</strong>
          )}
        </div>
      </div>
    </div>
  );
}

export function CampaignResultsBoard(p: CampaignResultsBoardProps): React.JSX.Element {
  if (!p.run || !p.summary) {
    return (
      <div className="wg-results-board">
        <div className="wg-box wg-empty">
          Press <strong>Launch simulation</strong> or <strong>Fast-forward</strong> above to produce the commander's summary, outcome odds and force losses.
        </div>
      </div>
    );
  }

  const { summary: s, run } = p;
  const sw = run.sweep_report;
  const n = s.runCount;
  const clock = s.live ? fmtHPlus(s.live.sim_elapsed_seconds) : "";
  const cards = [
    { label: `${s.inputs.nameA} conventional advantage`, prob: s.pA, cls: " wg-kpi-blue" },
    { label: "Operational stalemate", prob: s.pS, cls: " wg-kpi-amber" },
    { label: `${s.inputs.nameB} conventional advantage`, prob: s.pB, cls: " wg-kpi-red" },
    { label: "Ends in nuclear-shadow standoff", prob: s.pEsc, cls: "" },
  ];

  return (
    <div className="wg-results-board" role="region" aria-label="Campaign results">
      <div className="wg-controls wg-no-print">
        <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onSwitchToMap}>View operational map</button>
        <button type="button" className="wg-btn-xs" onClick={p.onOpenRdmModal}>Outcome detail and courses of action</button>
        <button type="button" className="wg-btn-xs" onClick={p.onExportAar}>After-action report</button>
      </div>

      <StaffBriefPanel title={s.title} brief={s.brief} onToast={p.onToast} onOpenGuide={p.onOpenGuide} />

      <section className="wg-box" aria-labelledby="wg-odds-h">
        <span id="wg-odds-h" className="wg-card-title">How often each outcome occurred in {n} simulation runs</span>
        <div className="wg-kpi-grid">
          {cards.map((c) => {
            const o = describeOdds(c.prob, n);
            return (
              <div key={c.label} className={`wg-kpi-card${c.cls}`}>
                <span className="wg-muted">{c.label}</span>
                <strong className="wg-kpi-num wg-mono">{o.runs} of {n}</strong>
                <span className="wg-muted">95% confidence {fmtPct(o.lo)} to {fmtPct(o.hi)}</span>
              </div>
            );
          })}
        </div>
        <p className="wg-guide-p">
          The first three are the conventional result and add up to all runs. Standoff runs are counted among them: in those
          runs a nuclear-backed side lost more than its existential threshold, so it would not accept the conventional result.
        </p>
      </section>

      <div className="wg-two-col">
        {sideLossCard("A", s.sideA, n, s.live?.side_a ?? null, clock)}
        {sideLossCard("B", s.sideB, n, s.live?.side_b ?? null, clock)}
      </div>

      {s.live && <ForceStatePanel live={s.live} nameA={s.inputs.nameA} nameB={s.inputs.nameB} runCount={n} />}

      <CampaignEnvelopeAndCoaPanel
        run={run} pinnedRun={p.pinnedRun} coaDiff={p.coaDiff}
        onPinBaseline={p.onPinBaseline} onComparePinned={p.onComparePinned}
      />

      <div className="wg-two-col">
        <section className="wg-box">
          <span className="wg-card-title">Coalition contributions</span>
          <table className="wg-tbl">
            <caption>
              Expected country losses are attributed from branch-specific operational MC quantiles weighted by each state's force mix and distance reach (LSG).
            </caption>
            <thead>
              <tr>
                <th scope="col">Country</th>
                <th scope="col">Side</th>
                <th scope="col">Reach</th>
                <th scope="col">Platforms committed</th>
                <th scope="col">Share of loss</th>
              </tr>
            </thead>
            <tbody>
              {s.countryRows.map((c) => (
                <tr key={`${c.side}-${c.iso3}`}>
                  <th scope="row">{c.name} <code>{c.iso3}</code></th>
                  <td>{c.side}</td>
                  <td className="wg-mono">{fmtPct(c.lsg)}</td>
                  <td className="wg-mono">{c.committed.toLocaleString()}</td>
                  <td className="wg-mono">{c.lostMid.toLocaleString()}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>

        <section className="wg-box">
          <span className="wg-card-title">What drives the result</span>
          <table className="wg-tbl">
            <caption>
              Each row moves one assumption across its cited range with the rest held at their most likely value. Swing is
              measured on the balance of combat power, a scale from -100 (all Side B) to +100 (all Side A).
            </caption>
            <thead>
              <tr>
                <th scope="col">Assumption</th>
                <th scope="col">Swing</th>
                <th scope="col">Relative size</th>
              </tr>
            </thead>
            <tbody>
              {sw.tornado_bars.map((t) => (
                <tr key={t.parameter_name}>
                  <th scope="row">{factorName(t.parameter_name)}</th>
                  <td className="wg-mono">{Math.round(t.swing_magnitude * 100)} points</td>
                  <td>
                    <div className="wg-bar-track">
                      <div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(t.swing_magnitude * 140))}%` }} />
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="wg-guide-p">
            Exploratory analysis: these results show what follows from cited open-source assumptions. They are not a prediction.
          </p>
        </section>
      </div>
    </div>
  );
}
