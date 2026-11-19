import React from "react";
import type { CoalitionRunRecordDto, ValidateCoalitionRespDto } from "./coalitionApi.js";
import { describeOdds, factorName, plainLabel } from "./staffBriefModel.js";

export interface DeterrenceAndSweepPanelProps {
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
}

const pct = (v: number | undefined): string => `${Math.round((v ?? 0) * 100)}%`;
const lossBand = (q: readonly [number, number, number]): string =>
  `favourable ${pct(q[0])}, most likely ${pct(q[1])}, severe ${pct(q[2])}`;

/** The four futures each Side A option is tested in (`rdm_sensitivity.rs`). */
const FUTURES: readonly (readonly [string, string])[] = [
  ["F1_Baseline", "Baseline"],
  ["F2_LowReadiness", "Side A low readiness"],
  ["F3_AdversarySurge", "Side B surge"],
  ["F4_AcuteEscalationShadow", "Acute escalation risk"],
];

function oddsTable(caption: string, probs: Readonly<Record<string, number>>, n: number): React.JSX.Element {
  return (
    <table className="wg-tbl">
      <caption>{caption}</caption>
      <thead>
        <tr><th scope="col">Outcome</th><th scope="col">Runs</th><th scope="col">95% confidence</th><th scope="col">Share</th></tr>
      </thead>
      <tbody>
        {Object.entries(probs).map(([key, prob]) => {
          const o = describeOdds(prob, n);
          return (
            <tr key={key}>
              <th scope="row">{key === "ExistentialDeterrenceStandoff" ? "Nuclear-shadow standoff" : plainLabel(key)}</th>
              <td className="wg-mono">{o.runs} of {n}</td>
              <td className="wg-mono">{pct(o.lo)} to {pct(o.hi)}</td>
              <td><div className="wg-bar-track"><div className="wg-bar-fill" style={{ width: `${Math.round(prob * 100)}%` }} /></div></td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export function DeterrenceAndSweepPanel({ validation, run }: DeterrenceAndSweepPanelProps): React.JSX.Element {
  const sw = run?.sweep_report ?? null;
  const det = sw?.deterrence_summary ?? null;
  const conv = sw?.conventional_outcome_probabilities ?? {};

  return (
    <main className="wg-lab-center" aria-label="Outcome detail, sensitivity and course-of-action comparison">
      <div className="wg-banner-conv" role="status">
        <strong>Conventional forces only.</strong> Nuclear, biological, chemical and radiological weapons cannot be played. Nuclear deterrence enters only as a loss threshold.
      </div>
      <div className="wg-banner-exp">
        <strong>Exploratory analysis.</strong> These tables show the spread of outcomes that follows from cited open-source assumptions. They are not predictions.
      </div>

      {validation && (
        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span className="wg-card-title">Force accounting</span>
            <span className="wg-pill-ok">{validation.total_allocated_units.toLocaleString()} platforms committed, none beyond national inventory</span>
          </div>
          <div className="wg-muted">
            Data snapshot {validation.as_of_year}, fingerprint <code>{validation.snapshot_sha256_hex.slice(0, 12)}</code>
          </div>
        </div>
      )}

      {!run || !sw || !det ? (
        <div className="wg-box wg-empty">
          Assign countries to Side A and Side B, then press <strong>Launch simulation</strong> or <strong>Fast-forward</strong> to see outcome shares, sensitivity and the course-of-action comparison.
        </div>
      ) : (
        <>
          <section className="wg-box">
            <div className="wg-sec-hdr">
              <span className="wg-card-title">Outcome shares across {sw.run_count} simulation runs</span>
              <span className="wg-pill">Replication number {run.scenario.master_seed} | result fingerprint <code>{run.final_state_sha256.slice(0, 12)}</code></span>
            </div>
            <div className="wg-two-col">
              {oddsTable("Conventional result on the battlefield, before the nuclear threshold rule", Object.keys(conv).length > 0 ? conv : sw.regime_probabilities, sw.run_count)}
              {oddsTable("How the war ends once the nuclear threshold rule is applied (a modelling assumption of this tool)", sw.regime_probabilities, sw.run_count)}
            </div>
            <div className="wg-muted">
              Share of committed platforms lost. Side A: {lossBand(sw.side_a_loss_ratio_p10_p50_p90)}. Side B: {lossBand(sw.side_b_loss_ratio_p10_p50_p90)}.
              Closeness to a nuclear threshold, where 1.00 means reached: average {det.mean_escalation_shadow_index.toFixed(2)}, severe case {det.p90_escalation_shadow_index.toFixed(2)}.
            </div>
          </section>

          <section className="wg-box">
            <span className="wg-card-title">Sensitivity: which assumption moves the result most</span>
            <table className="wg-tbl">
              <caption>
                Each row moves one assumption from the low end to the high end of its cited range and holds the rest at their most likely value.
                The measure is the balance of effective combat power, (A - B) / (A + B): +1.00 is all Side A, -1.00 all Side B.
              </caption>
              <thead>
                <tr>
                  <th scope="col">Assumption</th><th scope="col">At low end</th><th scope="col">Most likely</th>
                  <th scope="col">At high end</th><th scope="col">Swing</th>
                </tr>
              </thead>
              <tbody>
                {sw.tornado_bars.map((b) => (
                  <tr key={b.parameter_name}>
                    <th scope="row">{factorName(b.parameter_name)}</th>
                    <td className="wg-mono">{b.low_metric.toFixed(2)}</td>
                    <td className="wg-mono">{b.base_metric.toFixed(2)}</td>
                    <td className="wg-mono">{b.high_metric.toFixed(2)}</td>
                    <td className="wg-mono"><strong>{b.swing_magnitude.toFixed(2)}</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="wg-box">
            <span className="wg-card-title">Course-of-action comparison for Side A</span>
            <table className="wg-tbl">
              <caption>
                Three stylised Side A options scored in four futures. A score is the balance of combat power minus an escalation penalty.
                Regret is the shortfall against the best option in that future, so the lowest worst-case regret is the most robust choice.
              </caption>
              <thead>
                <tr>
                  <th scope="col">Course of action</th>
                  {FUTURES.map(([id, label]) => <th key={id} scope="col">{label}</th>)}
                  <th scope="col">Worst-case regret</th><th scope="col">Average regret</th>
                </tr>
              </thead>
              <tbody>
                {sw.rdm_regret_table.map((r) => (
                  <tr key={r.strategy_id}>
                    <th scope="row">{plainLabel(r.strategy_id)}<div className="wg-muted">{r.description}</div></th>
                    {FUTURES.map(([id]) => <td key={id} className="wg-mono">{(r.utility_by_future[id] ?? 0).toFixed(2)}</td>)}
                    <td className="wg-mono"><strong>{r.max_regret.toFixed(2)}</strong></td>
                    <td className="wg-mono">{r.mean_regret.toFixed(2)}</td>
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
