import React from "react";
import type { CoalitionRunRecordDto, ValidateCoalitionRespDto } from "./coalitionApi.js";

export interface DeterrenceAndSweepPanelProps {
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
}

function pct(v: number | undefined): string {
  return `${((v ?? 0) * 100).toFixed(1)}%`;
}

export function DeterrenceAndSweepPanel({ validation, run }: DeterrenceAndSweepPanelProps): React.JSX.Element {
  const sw = run?.sweep_report ?? null;
  const det = sw?.deterrence_summary ?? null;

  return (
    <main className="wg-lab-center" aria-label="Exploratory Campaign, Deterrence, Sensitivity and RDM Results">
      <div className="wg-banner-conv" role="status">
        <strong>GUARDRAIL 1 // CONVENTIONAL FORCES ONLY:</strong> Ring 1A <code>NoWmdInvariant</code> active. Zero nuclear, biological, chemical, or radiological weapons and zero ICBM/SLBM/SSBN strategic launchers are playable. Conventional SSN/CVN hulls pass by class code.
      </div>

      <div className="wg-banner-exp">
        <strong>GUARDRAIL 5 // EXPLORATORY ANALYSIS (RAND MR-1750 / MR-638):</strong>{" "}
        {sw?.exploratory_notice ??
          "Outputs display outcome distributions across cited open-source uncertainty intervals and never declare a single predictive winner."}
      </div>

      {validation ? (
        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span>RING 1A FORCE PACKAGE CONSERVATION (HAMILTON LARGEST-REMAINDER)</span>
            <span className="wg-pill-ok">VALIDATED // {validation.total_allocated_units} UNITS</span>
          </div>
          <div className="wg-muted">
            Frozen Snapshot ({validation.as_of_year}) SHA-256: <code>{validation.snapshot_sha256_hex.slice(0, 24)}...</code> |{" "}
            Allocated records: {validation.allocated_forces.length}
          </div>
        </div>
      ) : null}

      {!run || !sw || !det ? (
        <div className="wg-box wg-empty">
          Assign at least one country to <strong>[SIDE-A]</strong> and <strong>[SIDE-B]</strong>, select your Theater and Ground/Air/Navy forces, then press <strong>LAUNCH WARGAME</strong> to compute deterministic ECS adjudication, nuclear deterrence war-termination shadow (D-019), sensitivity tornado (UC-3), and Lempert RDM regret tables.
        </div>
      ) : (
        <>
          {run.theater_posture && (
            <section className={run.theater_posture === "CoreSecurityCompetition" ? "wg-posture-card wg-posture-core" : "wg-posture-card wg-posture-periph"}>
              <div className="wg-sec-hdr">
                <span className={run.theater_posture === "CoreSecurityCompetition" ? "wg-badge-core" : "wg-badge-periph"}>
                  {run.theater_posture === "CoreSecurityCompetition" ? "CORE SECURITY COMPETITION" : "PERIPHERY / EXPEDITIONARY"}
                </span>
                <span className="wg-pill">Primary Competition: {run.primary_security_competition_theater_id || run.scenario.theater_ref}</span>
              </div>
              <div style={{ fontSize: "0.7rem" }}>{run.posture_rationale}</div>
              {(run.side_posture_diagnostics ?? []).length > 0 && (
                <div className="wg-metrics">
                  {(run.side_posture_diagnostics ?? []).map((d) => (
                    <span key={d.side_id}>
                      <strong>[{d.side_id.toUpperCase()}]</strong> Heavy Ground: {d.post_cap_heavy_ground_units}/{d.pre_cap_heavy_ground_units} (Lift Cap {d.expeditionary_lift_capacity}) | Breakpoint x{d.breakpoint_multiplier.toFixed(2)} | Homeland D-019: {d.homeland_deterrence_active ? "ACTIVE" : "PERIPHERY-SCOPED OFF"}
                    </span>
                  ))}
                </div>
              )}
            </section>
          )}
          <section className="wg-box" aria-labelledby="wg-det-hdr">
            <div className="wg-sec-hdr">
              <span id="wg-det-hdr">D-019 // STRATEGIC NUCLEAR DETERRENCE &amp; EXISTENTIAL NON-CAPITULATION (RAND RR-3144)</span>
              <span className="wg-clock">RUN {run.run_id}</span>
            </div>
            <p className="wg-muted" style={{ margin: 0 }}>{det.deterrence_mechanism_note}</p>
            <table className="wg-tbl">
              <caption>Strategic deterrence posture, existential loss thresholds, and escalation shadow metrics</caption>
              <thead>
                <tr>
                  <th scope="col">Coalition / Metric</th>
                  <th scope="col">Posture Status</th>
                  <th scope="col">Existential Loss Threshold</th>
                  <th scope="col">Standoff / Shadow Index</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><strong>[SIDE-A]</strong> {run.scenario.sides[0]?.members.join("+")}</td>
                  <td>{det.side_a_nuclear_backed ? "[NUCLEAR-BACKED]" : "[CONVENTIONAL-ONLY]"}</td>
                  <td>{pct(det.side_a_existential_threshold)} force/core loss</td>
                  <td>Existential Standoff Prob: <strong>{pct(det.existential_standoff_probability)}</strong></td>
                </tr>
                <tr>
                  <td><strong>[SIDE-B]</strong> {run.scenario.sides[1]?.members.join("+")}</td>
                  <td>{det.side_b_nuclear_backed ? "[NUCLEAR-BACKED]" : "[CONVENTIONAL-ONLY]"}</td>
                  <td>{pct(det.side_b_existential_threshold)} force/core loss</td>
                  <td>
                    Mean Shadow: <strong>{det.mean_escalation_shadow_index.toFixed(3)}</strong> | P90:{" "}
                    <strong>{det.p90_escalation_shadow_index.toFixed(3)}</strong>
                  </td>
                </tr>
              </tbody>
            </table>
          </section>

          <section className="wg-box" aria-labelledby="wg-mc-hdr">
            <div className="wg-sec-hdr">
              <span id="wg-mc-hdr">MONTE CARLO REGIME DISTRIBUTION &amp; LOSS QUANTILES (N = {sw.run_count}, SEED = {run.scenario.master_seed})</span>
              <span className="wg-pill">ECS SHA-256: {run.final_state_sha256.slice(0, 12)}...</span>
            </div>
            <table className="wg-tbl">
              <caption>Campaign outcome regime probabilities across {sw.run_count} ChaCha8Rng Monte Carlo realizations</caption>
              <thead>
                <tr>
                  <th scope="col">Outcome Regime</th>
                  <th scope="col">Probability</th>
                  <th scope="col">Visual Share</th>
                </tr>
              </thead>
              <tbody>
                {Object.entries(sw.regime_probabilities).map(([reg, prob]) => (
                  <tr key={reg}>
                    <td><code>{reg}</code></td>
                    <td><strong>{pct(prob)}</strong></td>
                    <td>
                      <div className="wg-bar-track" aria-hidden="true">
                        <div className="wg-bar-fill" style={{ width: `${Math.min(100, Math.round(prob * 100))}%` }} />
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <div className="wg-metrics">
              <span>
                <strong>[SIDE-A] Loss P10/P50/P90:</strong>{" "}
                {sw.side_a_loss_ratio_p10_p50_p90.map((x) => pct(x)).join(" / ")}
              </span>
              <span>
                <strong>[SIDE-B] Loss P10/P50/P90:</strong>{" "}
                {sw.side_b_loss_ratio_p10_p50_p90.map((x) => pct(x)).join(" / ")}
              </span>
              <span>
                <strong>Boulding LSG:</strong>{" "}
                {Object.entries(run.boulding_lsg_by_iso3)
                  .map(([iso, m]) => `${iso}=${m.toFixed(2)}`)
                  .join(", ")}
              </span>
            </div>
          </section>

          <section className="wg-box" aria-labelledby="wg-torn-hdr">
            <div className="wg-sec-hdr">
              <span id="wg-torn-hdr">UC-3 // PARAMETER SENSITIVITY TORNADO (NET ADVANTAGE SWING)</span>
            </div>
            <table className="wg-tbl">
              <caption>One-at-a-time parameter sensitivity sorted by net advantage swing magnitude</caption>
              <thead>
                <tr>
                  <th scope="col">Parameter</th>
                  <th scope="col">Low</th>
                  <th scope="col">Base</th>
                  <th scope="col">High</th>
                  <th scope="col">Swing</th>
                </tr>
              </thead>
              <tbody>
                {sw.tornado_bars.map((b) => (
                  <tr key={b.parameter_name}>
                    <td>{b.parameter_name}</td>
                    <td>{b.low_metric.toFixed(3)}</td>
                    <td>{b.base_metric.toFixed(3)}</td>
                    <td>{b.high_metric.toFixed(3)}</td>
                    <td><strong>{b.swing_magnitude.toFixed(3)}</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="wg-box" aria-labelledby="wg-rdm-hdr">
            <div className="wg-sec-hdr">
              <span id="wg-rdm-hdr">UC-3 // LEMPERT ROBUST DECISION MAKING (RDM) REGRET MATRIX (RAND MR-1626)</span>
            </div>
            <table className="wg-tbl">
              <caption>Strategy utility across plausible futures F1 to F4 and minimax regret metrics</caption>
              <thead>
                <tr>
                  <th scope="col">Strategy</th>
                  <th scope="col">F1 Base</th>
                  <th scope="col">F2 LowRdy</th>
                  <th scope="col">F3 Surge</th>
                  <th scope="col">F4 EscShadow</th>
                  <th scope="col">Max Regret</th>
                  <th scope="col">Mean Regret</th>
                </tr>
              </thead>
              <tbody>
                {sw.rdm_regret_table.map((r) => (
                  <tr key={r.strategy_id}>
                    <td title={r.description}><strong>{r.strategy_id}</strong></td>
                    <td>{(r.utility_by_future["F1_Baseline"] ?? 0).toFixed(2)}</td>
                    <td>{(r.utility_by_future["F2_LowReadiness"] ?? 0).toFixed(2)}</td>
                    <td>{(r.utility_by_future["F3_AdversarySurge"] ?? 0).toFixed(2)}</td>
                    <td>{(r.utility_by_future["F4_AcuteEscalationShadow"] ?? 0).toFixed(2)}</td>
                    <td><strong>{r.max_regret.toFixed(3)}</strong></td>
                    <td>{r.mean_regret.toFixed(3)}</td>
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
