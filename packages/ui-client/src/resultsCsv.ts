// Research results export (D-036). Pure; covered by tools/test-staff-brief.mjs.
import { describeOdds, sideHidden, type BriefInputs } from "./staffBriefModel.js";
import type { LiveSideDto } from "./wargameClient.js";

export interface CsvInputs extends BriefInputs {
  readonly runId: string;
  readonly scenarioName: string;
  readonly seed: number;
  readonly horizonS: number;
}

/** Tidy research export: one fact per row, with run counts and 95% ranges on every outcome share. */
export function buildResultsCsv(i: CsvInputs): string {
  const sw = i.sweep;
  const n = sw.run_count;
  const cell = (v: string | number): string => {
    const t = String(v);
    return /[",\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t;
  };
  const row = (...c: (string | number)[]): string => [...c, "", "", "", ""].slice(0, 6).map(cell).join(",");
  const share = (section: string, probs: Readonly<Record<string, number>>): string[] =>
    Object.entries(probs).map(([k, p]) => {
      const o = describeOdds(p, n);
      return row(section, k, p, +o.lo.toFixed(4), +o.hi.toFixed(4), `${o.runs} of ${n} runs`);
    });
  const lossNote = "share of committed platforms: value is the median, low and high the 10th and 90th percentile";
  const [a10, a50, a90] = sw.side_a_loss_ratio_p10_p50_p90;
  const [b10, b50, b90] = sw.side_b_loss_ratio_p10_p50_p90;
  const observed = (key: string, s: LiveSideDto): string[] =>
    sideHidden(s) ? [] : [
      row("observed_losses", key, s.lost_hulls, "", "", `of ${s.initial_hulls} platforms`),
      ...s.branches.map((br) => row("observed_branch_losses", `${key} ${br.branch}`, br.lost_hulls, "", "", `of ${br.initial_hulls} platforms`)),
    ];
  return [
    "section,item,value,low,high,note",
    row("run", "id", i.runId),
    row("run", "scenario", i.scenarioName),
    row("run", "data_year", i.dataYear),
    row("run", "replication_number", i.seed),
    row("run", "simulation_runs", n),
    row("run", "window_seconds", i.horizonS),
    row("run", "reference", i.reference),
    ...share("conventional_outcome", sw.conventional_outcome_probabilities ?? {}),
    ...share("war_termination", sw.regime_probabilities),
    row("loss_share", "side_a", a50, a10, a90, lossNote),
    row("loss_share", "side_b", b50, b10, b90, lossNote),
    ...sw.tornado_bars.map((t) => row("sensitivity", t.parameter_name, t.swing_magnitude, t.low_metric, t.high_metric, "swing in net advantage")),
    ...sw.rdm_regret_table.map((r) => row("course_of_action", r.strategy_id, r.max_regret, "", "", `worst-case regret; mean regret ${r.mean_regret}`)),
    ...(i.live ? [...observed("side_a", i.live.side_a), ...observed("side_b", i.live.side_b)] : []),
  ].join("\n");
}
