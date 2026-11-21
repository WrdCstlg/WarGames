import React from "react";
import type { CoaCompareRespDto, CoalitionRunRecordDto } from "./coalitionApi.js";
import { fmtPct } from "./campaignResultsModel.js";
import { plainLabel } from "./staffBriefModel.js";

export interface CampaignEnvelopeAndCoaPanelProps {
  readonly run: CoalitionRunRecordDto;
  readonly pinnedRun: CoalitionRunRecordDto | null;
  readonly coaDiff: CoaCompareRespDto | null;
  readonly onPinBaseline: () => void;
  readonly onComparePinned: () => void;
}

const fmtHr = (h: number): string => (h >= 48 ? `D+${Math.round(h / 24)}` : `H+${Math.round(h)}h`);
const fmtPp = (d: number): string => `${d >= 0 ? "+" : ""}${(d * 100).toFixed(1)} pp`;

export function CampaignEnvelopeAndCoaPanel(p: CampaignEnvelopeAndCoaPanelProps): React.JSX.Element {
  const sw = p.run.sweep_report;
  const pts = sw.timeline_quantiles ?? [];
  const culm = sw.culmination_summary;
  const maxHr = Math.max(2, pts[pts.length - 1]?.elapsed_hours ?? 168);
  const xAt = (h: number) => 36 + (h / maxHr) * 440;
  const yAt = (r: number) => 130 - Math.min(1, Math.max(0, r)) * 112;
  const poly = (fn: (pt: (typeof pts)[number]) => number) => pts.map((pt) => `${xAt(pt.elapsed_hours).toFixed(1)},${yAt(fn(pt)).toFixed(1)}`).join(" ");
  const band = (loFn: (pt: (typeof pts)[number]) => number, hiFn: (pt: (typeof pts)[number]) => number) =>
    `${pts.map((pt) => `${xAt(pt.elapsed_hours).toFixed(1)},${yAt(hiFn(pt)).toFixed(1)}`).join(" ")} ${[...pts].reverse().map((pt) => `${xAt(pt.elapsed_hours).toFixed(1)},${yAt(loFn(pt)).toFixed(1)}`).join(" ")}`;

  const brA = sw.side_a_branch_loss_quantiles ?? [];
  const brB = sw.side_b_branch_loss_quantiles ?? [];

  return (
    <>
      {pts.length >= 2 && (
        <section className="wg-box" aria-labelledby="wg-env-h">
          <div className="wg-sec-hdr">
            <span id="wg-env-h" className="wg-card-title">Operational campaign trajectory ({fmtHr(maxHr)}, P10-P90 envelope)</span>
            {culm && (
              <span className="wg-muted wg-mono">
                FLOT P50 {culm.flot_km_p10_p50_p90[1] >= 0 ? "+" : ""}{culm.flot_km_p10_p50_p90[1].toFixed(1)} km | Culm A {fmtPct(culm.side_a_culmination_probability)} / B {fmtPct(culm.side_b_culmination_probability)}
              </span>
            )}
          </div>
          <svg viewBox="0 0 500 154" style={{ width: "100%", maxHeight: 170 }} role="img" aria-label="P10 to P90 cumulative loss trajectory over time for Side A and Side B">
            {[0, 0.25, 0.5, 0.75, 1].map((g) => (
              <g key={g}>
                <line x1={36} x2={476} y1={yAt(g)} y2={yAt(g)} stroke="#2b3a4a" strokeWidth={0.7} />
                <text x={32} y={yAt(g) + 3} textAnchor="end" fontSize={9} fill="#9fb2c7">{Math.round(g * 100)}%</text>
              </g>
            ))}
            <polygon points={band((x) => x.side_a_loss_p10_p50_p90[0], (x) => x.side_a_loss_p10_p50_p90[2])} fill="#38bdf8" fillOpacity={0.18} />
            <polygon points={band((x) => x.side_b_loss_p10_p50_p90[0], (x) => x.side_b_loss_p10_p50_p90[2])} fill="#f87171" fillOpacity={0.18} />
            <polyline fill="none" stroke="#38bdf8" strokeWidth={2} points={poly((x) => x.side_a_loss_p10_p50_p90[1])} />
            <polyline fill="none" stroke="#f87171" strokeWidth={2} strokeDasharray="5 3" points={poly((x) => x.side_b_loss_p10_p50_p90[1])} />
            {pts.map((pt) => (
              <text key={pt.elapsed_hours} x={xAt(pt.elapsed_hours)} y={146} textAnchor="middle" fontSize={9} fill="#9fb2c7">{fmtHr(pt.elapsed_hours)}</text>
            ))}
          </svg>
          <details className="wg-details">
            <summary>Trajectory data ({pts.length} checkpoints)</summary>
            <table className="wg-tbl">
              <caption>Loss quantiles, FLOT, and PGM stocks</caption>
              <thead><tr><th scope="col">Time</th><th scope="col">Phase</th><th scope="col">A P50</th><th scope="col">B P50</th><th scope="col">FLOT</th><th scope="col">PGM</th></tr></thead>
              <tbody>
                {pts.map((pt) => (
                  <tr key={pt.elapsed_hours}>
                    <th scope="row" className="wg-mono">{fmtHr(pt.elapsed_hours)}</th>
                    <td>{pt.phase_label}</td>
                    <td className="wg-mono">{fmtPct(pt.side_a_loss_p10_p50_p90[1])}</td>
                    <td className="wg-mono">{fmtPct(pt.side_b_loss_p10_p50_p90[1])}</td>
                    <td className="wg-mono">{pt.flot_km_p10_p50_p90[1].toFixed(1)} km</td>
                    <td className="wg-mono">{fmtPct(pt.side_a_pgm_remaining_p50)}/{fmtPct(pt.side_b_pgm_remaining_p50)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        </section>
      )}

      {(brA.length > 0 || brB.length > 0) && (
        <section className="wg-box" aria-label="Operational MC branch attrition">
          <span className="wg-card-title">Branch losses (MC P10 / P50 / P90)</span>
          <table className="wg-tbl">
            <caption>Branch-specific attrition across Air, Maritime, and Ground phases</caption>
            <thead><tr><th scope="col">Branch</th><th scope="col">Committed</th><th scope="col">P10</th><th scope="col">P50</th><th scope="col">P90</th></tr></thead>
            <tbody>
              {[...brA.map((b) => ["A", b] as const), ...brB.map((b) => ["B", b] as const)].filter(([, b]) => b.initial_hulls > 0).map(([s, b]) => (
                <tr key={`${s}-${b.branch}`}>
                  <th scope="row">{s}: {plainLabel(b.branch)}</th>
                  <td className="wg-mono">{b.initial_hulls.toLocaleString()}</td>
                  <td className="wg-mono">{b.lost_hulls_p10_p50_p90[0].toLocaleString()} ({fmtPct(b.loss_ratio_p10_p50_p90[0])})</td>
                  <td className="wg-mono"><strong>{b.lost_hulls_p10_p50_p90[1].toLocaleString()} ({fmtPct(b.loss_ratio_p10_p50_p90[1])})</strong></td>
                  <td className="wg-mono">{b.lost_hulls_p10_p50_p90[2].toLocaleString()} ({fmtPct(b.loss_ratio_p10_p50_p90[2])})</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      <section className="wg-box" aria-label="COA comparison">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">COA comparison</span>
          <div className="wg-controls">
            <button type="button" className="wg-btn-xs" onClick={p.onPinBaseline}>
              {p.pinnedRun?.run_id === p.run.run_id ? "Pinned baseline" : "Pin baseline"}
            </button>
            <button type="button" className="wg-btn-xs wg-chip-on" disabled={!p.pinnedRun || p.pinnedRun.run_id === p.run.run_id} onClick={p.onComparePinned}>
              Compare COA
            </button>
          </div>
        </div>
        {p.coaDiff ? (
          <div className="wg-muted">
            <div><strong>{p.coaDiff.summary_prose}</strong></div>
            <div className="wg-mono">
              A: {fmtPp(p.coaDiff.side_a_p50_loss_delta)} | B: {fmtPp(p.coaDiff.side_b_p50_loss_delta)} | RDM: {plainLabel(p.coaDiff.rdm_best_strategy_baseline)} -&gt; {plainLabel(p.coaDiff.rdm_best_strategy_candidate)}
            </div>
          </div>
        ) : (
          <div className="wg-muted">
            {p.pinnedRun
              ? `Baseline: ${p.pinnedRun.scenario.name}. Launch another run to compare.`
              : "Pin baseline, adjust setup, and launch another run to diff."}
          </div>
        )}
      </section>
    </>
  );
}
