import React from "react";
import type { CoalitionRunRecordDto, ValidateCoalitionRespDto } from "./coalitionApi.js";

export interface DeterrenceAndSweepPanelProps {
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
}

const pct = (v: number | undefined): string => `${((v ?? 0) * 100).toFixed(1)}%`;

export function DeterrenceAndSweepPanel({ validation, run }: DeterrenceAndSweepPanelProps): React.JSX.Element {
  const sw = run?.sweep_report ?? null;
  const det = sw?.deterrence_summary ?? null;
  const conv = sw?.conventional_outcome_probabilities ?? {};

  return (
    <main className="wg-lab-center" aria-label="Exploratory campaign outcomes, deterrence, sensitivity and RDM results">
      <div className="wg-banner-conv" role="status">
        <strong>Conventional forces only:</strong> Ring 1A <code>NoWmdInvariant</code> active. Zero nuclear, biological, chemical, or radiological weapons are playable.
      </div>
      <div className="wg-banner-exp">
        <strong>Exploratory uncertainty analysis (RAND MR-1750 / MR-638):</strong>{" "}
        {sw?.exploratory_notice ?? "Outputs display outcome distributions across cited open-source uncertainty intervals rather than single point predictions."}
      </div>

      {validation && (
        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span className="wg-card-title">Force package conservation (Hamilton largest-remainder)</span>
            <span className="wg-pill-ok">Validated: {validation.total_allocated_units.toLocaleString()} units</span>
          </div>
          <div className="wg-muted">
            Frozen snapshot ({validation.as_of_year}) SHA-256: <code className="wg-mono">{validation.snapshot_sha256_hex.slice(0, 24)}...</code> | Allocations: {validation.allocated_forces.length}
          </div>
        </div>
      )}

      {!run || !sw || !det ? (
        <div className="wg-box wg-empty">
          Assign countries to Side A and Side B, then press <strong>Launch simulation</strong> or <strong>Fast-forward</strong> to compute conventional victory probabilities, expected platform losses, sensitivity swings, and RDM regret tables.
        </div>
      ) : (
        <>
          <section className="wg-box">
            <div className="wg-sec-hdr">
              <span className="wg-card-title">Conventional victory probabilities &amp; war-termination regimes (N = {sw.run_count})</span>
              <span className="wg-pill wg-mono">Seed {run.scenario.master_seed} | ECS {run.final_state_sha256.slice(0, 12)}...</span>
            </div>
            <div className="wg-two-col">
              <table className="wg-tbl">
                <caption>Conventional battlefield advantage probabilities (before nuclear war-termination censoring)</caption>
                <thead><tr><th scope="col">Conventional outcome</th><th scope="col">Prob.</th><th scope="col">Share</th></tr></thead>
                <tbody>
                  {Object.entries(Object.keys(conv).length > 0 ? conv : sw.regime_probabilities).map(([reg, prob]) => (
                    <tr key={reg}>
                      <td>{reg.replace(/([A-Z])/g, " $1").trim()}</td>
                      <td className="wg-mono"><strong>{pct(prob)}</strong></td>
                      <td><div className="wg-bar-track"><div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(prob * 100))}%` }} /></div></td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <table className="wg-tbl">
                <caption>War-termination regimes including existential nuclear standoff (RAND RR-3144)</caption>
                <thead><tr><th scope="col">War-termination regime</th><th scope="col">Prob.</th><th scope="col">Share</th></tr></thead>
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
            </div>
            <div className="wg-metrics">
              <span><strong>Side A loss P10 / P50 / P90:</strong> <code className="wg-mono">{sw.side_a_loss_ratio_p10_p50_p90.map(pct).join(" / ")}</code></span>
              <span><strong>Side B loss P10 / P50 / P90:</strong> <code className="wg-mono">{sw.side_b_loss_ratio_p10_p50_p90.map(pct).join(" / ")}</code></span>
              <span><strong>Escalation shadow (mean / P90):</strong> <code className="wg-mono">{det.mean_escalation_shadow_index.toFixed(3)} / {det.p90_escalation_shadow_index.toFixed(3)}</code></span>
            </div>
          </section>

          <section className="wg-box">
            <span className="wg-card-title">Parameter sensitivity tornado (net advantage swing)</span>
            <table className="wg-tbl">
              <caption>One-at-a-time parameter sensitivity sorted by net advantage swing magnitude</caption>
              <thead><tr><th scope="col">Parameter</th><th scope="col">Low</th><th scope="col">Base</th><th scope="col">High</th><th scope="col">Swing</th></tr></thead>
              <tbody>
                {sw.tornado_bars.map((b) => (
                  <tr key={b.parameter_name}>
                    <td>{b.parameter_name}</td>
                    <td className="wg-mono">{b.low_metric.toFixed(3)}</td>
                    <td className="wg-mono">{b.base_metric.toFixed(3)}</td>
                    <td className="wg-mono">{b.high_metric.toFixed(3)}</td>
                    <td className="wg-mono"><strong>{b.swing_magnitude.toFixed(3)}</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="wg-box">
            <span className="wg-card-title">Robust decision making (RDM) strategy regret matrix (RAND MR-1626)</span>
            <table className="wg-tbl">
              <caption>Strategy utility across plausible futures F1 to F4 and minimax regret metrics</caption>
              <thead>
                <tr>
                  <th scope="col">Strategy</th><th scope="col">F1 Base</th><th scope="col">F2 LowRdy</th>
                  <th scope="col">F3 Surge</th><th scope="col">F4 EscShadow</th><th scope="col">Max regret</th><th scope="col">Mean regret</th>
                </tr>
              </thead>
              <tbody>
                {sw.rdm_regret_table.map((r) => (
                  <tr key={r.strategy_id}>
                    <td title={r.description}><strong>{r.strategy_id.replace(/_/g, " ")}</strong></td>
                    <td className="wg-mono">{(r.utility_by_future["F1_Baseline"] ?? 0).toFixed(2)}</td>
                    <td className="wg-mono">{(r.utility_by_future["F2_LowReadiness"] ?? 0).toFixed(2)}</td>
                    <td className="wg-mono">{(r.utility_by_future["F3_AdversarySurge"] ?? 0).toFixed(2)}</td>
                    <td className="wg-mono">{(r.utility_by_future["F4_AcuteEscalationShadow"] ?? 0).toFixed(2)}</td>
                    <td className="wg-mono"><strong>{r.max_regret.toFixed(3)}</strong></td>
                    <td className="wg-mono">{r.mean_regret.toFixed(3)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        </>
      )}
    </main>
  );
}
