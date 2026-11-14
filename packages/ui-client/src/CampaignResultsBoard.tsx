import React from "react";
import type { CoalitionRunRecordDto } from "./coalitionApi.js";
import { fmtPct, type CampaignResultsSummary, type SideLossSummary } from "./campaignResultsModel.js";

export interface CampaignResultsBoardProps {
  readonly run: CoalitionRunRecordDto | null;
  readonly summary: CampaignResultsSummary | null;
  readonly currentTick: number;
  readonly confirmedKills: number;
  readonly onSwitchToMap: () => void;
  readonly onOpenRdmModal: () => void;
  readonly onExportAar: () => void;
}

function renderSideLossCard(side: "A" | "B", s: SideLossSummary): React.JSX.Element {
  const survPct = Math.max(0, 1 - s.lossP50Pct);
  return (
    <div className={side === "A" ? "wg-party-side wg-party-side-a" : "wg-party-side wg-party-side-b"}>
      <div className="wg-party-side-hdr">
        <div className="wg-controls">
          <span className={side === "A" ? "wg-glyph-a" : "wg-glyph-b"} aria-hidden="true">{side}</span>
          <strong>{s.sideLabel}</strong>
        </div>
        <span className="wg-pill wg-mono">{s.committedUnits.toLocaleString()} committed units</span>
      </div>
      <div className="wg-res-loss-grid">
        <div className="wg-res-stat">
          <span className="wg-muted">Expected losses (median P50)</span>
          <strong className="wg-red wg-mono">-{s.lossP50Units.toLocaleString()} units ({fmtPct(s.lossP50Pct)})</strong>
        </div>
        <div className="wg-res-stat">
          <span className="wg-muted">Expected surviving force</span>
          <strong style={{ color: "#86efac" }} className="wg-mono">{s.survivingP50Units.toLocaleString()} units ({fmtPct(survPct)})</strong>
        </div>
      </div>
      <div className="wg-bar-track" aria-label={`${s.sideLabel} surviving vs lost share`}>
        <div className={side === "A" ? "wg-ratio-a" : "wg-ratio-b"} style={{ width: `${Math.round(survPct * 100)}%` }} />
      </div>
      <div className="wg-kv">
        <span className="wg-muted">
          Loss range (best P10 to severe P90): <strong className="wg-mono">{s.lossP10Units.toLocaleString()} ({fmtPct(s.lossP10Pct)})</strong> to{" "}
          <strong className="wg-mono">{s.lossP90Units.toLocaleString()} ({fmtPct(s.lossP90Pct)})</strong>
        </span>
        {s.liveInitialHulls !== null && s.liveLostHulls !== null && s.liveSurvivingHulls !== null ? (
          <span className="wg-tag wg-mono">
            Live hulls: {s.liveSurvivingHulls}/{s.liveInitialHulls} (-{s.liveLostHulls} lost)
          </span>
        ) : (
          <span className="wg-muted">Live enemy hulls hidden by fog-of-war</span>
        )}
      </div>
    </div>
  );
}

export function CampaignResultsBoard(p: CampaignResultsBoardProps): React.JSX.Element {
  if (!p.run || !p.summary) {
    return (
      <div className="wg-results-board">
        <div className="wg-box wg-empty">
          Press <strong>Launch simulation</strong> or <strong>Fast-forward</strong> above to compute victory probabilities, expected platform losses, branch attrition, and per-country casualty exposure.
        </div>
      </div>
    );
  }

  const { summary: s, run } = p;
  const sw = run.sweep_report;
  const bestRdm = [...sw.rdm_regret_table].sort((a, b) => a.max_regret - b.max_regret)[0] ?? null;
  const wA = Math.max(0, Math.round(s.sideAVictoryProb * 100));
  const wS = Math.max(0, Math.round(s.stalemateProb * 100));
  const wB = Math.max(0, 100 - wA - wS);

  return (
    <div className="wg-results-board" role="region" aria-label="Campaign outcome, possibility of victory, and force losses">
      <div className={`wg-verdict-banner wg-verdict-${s.headlineTone}`}>
        <div className="wg-sec-hdr">
          <strong className="wg-verdict-title">{s.headlineTitle}</strong>
          <div className="wg-controls">
            <span className="wg-tag">{s.powerRatioLabel}</span>
            <span className="wg-tag">{s.exchangeRatioLabel}</span>
            <button type="button" className="wg-btn-xs" onClick={p.onOpenRdmModal}>Full RDM &amp; tornado...</button>
            <button type="button" className="wg-btn-xs" onClick={p.onExportAar}>Download AAR (.md)</button>
            <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onSwitchToMap}>View operational map</button>
          </div>
        </div>
        <p className="wg-verdict-sub">{s.headlineSubtitle}</p>
        <div className="wg-tri-bar" aria-label="Conventional outcome probability split">
          {wA > 0 && <div className="wg-tri-a" style={{ width: `${wA}%` }} title={`Side A victory: ${fmtPct(s.sideAVictoryProb)}`} />}
          {wS > 0 && <div className="wg-tri-s" style={{ width: `${wS}%` }} title={`Stalemate: ${fmtPct(s.stalemateProb)}`} />}
          {wB > 0 && <div className="wg-tri-b" style={{ width: `${wB}%` }} title={`Side B victory: ${fmtPct(s.sideBVictoryProb)}`} />}
        </div>
      </div>

      <div className="wg-kpi-grid">
        <div className="wg-kpi-card wg-kpi-blue">
          <span className="wg-muted">Side A possibility of victory</span>
          <strong className="wg-kpi-num wg-mono">{fmtPct(s.sideAVictoryProb)}</strong>
          <span className="wg-muted">Conventional advantage across {sw.run_count} runs</span>
        </div>
        <div className="wg-kpi-card wg-kpi-amber">
          <span className="wg-muted">Operational stalemate</span>
          <strong className="wg-kpi-num wg-mono">{fmtPct(s.stalemateProb)}</strong>
          <span className="wg-muted">Mutual denial / contested front</span>
        </div>
        <div className="wg-kpi-card wg-kpi-red">
          <span className="wg-muted">Side B possibility of victory</span>
          <strong className="wg-kpi-num wg-mono">{fmtPct(s.sideBVictoryProb)}</strong>
          <span className="wg-muted">Conventional advantage across {sw.run_count} runs</span>
        </div>
        <div className="wg-kpi-card">
          <span className="wg-muted">Nuclear escalation standoff risk</span>
          <strong className="wg-kpi-num wg-mono" style={{ color: s.escalationStandoffProb >= 0.25 ? "#fde68a" : "#86efac" }}>
            {fmtPct(s.escalationStandoffProb)}
          </strong>
          <span className="wg-muted">Shadow index P90: {sw.deterrence_summary.p90_escalation_shadow_index.toFixed(2)} (Tick {p.currentTick}, {p.confirmedKills} live kills)</span>
        </div>
      </div>

      <div className="wg-two-col">
        {renderSideLossCard("A", s.sideA)}
        {renderSideLossCard("B", s.sideB)}
      </div>

      <section className="wg-box">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Expected losses &amp; surviving forces by military branch (median P50)</span>
          <span className="wg-muted">Ground, Air, Naval &amp; Air Defense/Strike</span>
        </div>
        <table className="wg-tbl">
          <caption>Committed units, expected median campaign losses, and surviving forces across service branches</caption>
          <thead>
            <tr>
              <th scope="col">Military branch</th>
              <th scope="col">Side A committed</th>
              <th scope="col">Side A losses</th>
              <th scope="col">Side A surviving</th>
              <th scope="col">Side B committed</th>
              <th scope="col">Side B losses</th>
              <th scope="col">Side B surviving</th>
            </tr>
          </thead>
          <tbody>
            {s.branchRows.map((r) => (
              <tr key={r.branchId}>
                <td><strong>{r.title}</strong></td>
                <td className="wg-mono">{r.committedA.toLocaleString()}</td>
                <td className="wg-mono wg-red">-{r.expectedLostA.toLocaleString()}</td>
                <td className="wg-mono">{r.survivingA.toLocaleString()}</td>
                <td className="wg-mono">{r.committedB.toLocaleString()}</td>
                <td className="wg-mono wg-red">-{r.expectedLostB.toLocaleString()}</td>
                <td className="wg-mono">{r.survivingB.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <div className="wg-two-col">
        <section className="wg-box">
          <span className="wg-card-title">Coalition country commitments &amp; expected losses</span>
          <table className="wg-tbl">
            <caption>Per-country committed units, Boulding distance efficiency, and median expected platform losses</caption>
            <thead>
              <tr>
                <th scope="col">Country</th>
                <th scope="col">Side</th>
                <th scope="col">LSG</th>
                <th scope="col">Committed</th>
                <th scope="col">Est. losses</th>
                <th scope="col">Surviving</th>
              </tr>
            </thead>
            <tbody>
              {s.countryRows.slice(0, 12).map((c) => (
                <tr key={`${c.side}-${c.iso3}`}>
                  <td><strong>{c.name}</strong> <code className="wg-mono">{c.iso3}</code></td>
                  <td>{c.side === "A" ? "Side A" : "Side B"}</td>
                  <td className="wg-mono">{(c.lsg * 100).toFixed(0)}%</td>
                  <td className="wg-mono">{c.committedUnits.toLocaleString()}</td>
                  <td className="wg-mono wg-red">-{c.expectedLostP50.toLocaleString()} ({fmtPct(c.lossPctP50)})</td>
                  <td className="wg-mono">{c.survivingP50.toLocaleString()}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>

        <section className="wg-box">
          <div className="wg-sec-hdr">
            <span className="wg-card-title">Key victory drivers &amp; recommended strategy</span>
            {bestRdm && <span className="wg-pill-ok">Best posture: {bestRdm.strategy_id.replace(/_/g, " ")}</span>}
          </div>
          <table className="wg-tbl">
            <caption>Sensitivity parameters ranked by how strongly they swing campaign advantage</caption>
            <thead>
              <tr>
                <th scope="col">Factor</th>
                <th scope="col">Advantage swing</th>
                <th scope="col">Impact</th>
              </tr>
            </thead>
            <tbody>
              {sw.tornado_bars.slice(0, 5).map((t) => (
                <tr key={t.parameter_name}>
                  <td>{t.parameter_name}</td>
                  <td className="wg-mono"><strong>{(t.swing_magnitude * 100).toFixed(1)} pts</strong></td>
                  <td>
                    <div className="wg-bar-track">
                      <div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(t.swing_magnitude * 140))}%` }} />
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="wg-muted">{sw.exploratory_notice}</div>
        </section>
      </div>
    </div>
  );
}
