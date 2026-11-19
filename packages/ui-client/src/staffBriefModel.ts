// Pure staff-brief model (D-036). Type-only imports keep it testable by tools/test-staff-brief.mjs.
import type { CoalitionSweepReportDto } from "./coalitionApi.js";
import type { LiveOutcomeDto, LiveSideDto } from "./wargameClient.js";

const ACRONYMS = /^(SEAD|ISR|AEW|CAP|IADS|SHORAD|FOW|UCAV|C2)$/;
const pc = (v: number): string => `${Math.round(v * 100)}%`;

/** Whole-percent share of a count; a non-zero loss never rounds down to "0%". */
export const shareOf = (part: number, whole: number): string => {
  if (whole <= 0) return "0%";
  const p = (part / whole) * 100;
  return part > 0 && p < 0.5 ? "under 1%" : `${Math.round(p)}%`;
};
const num = (v: number): string => v.toLocaleString("en-US");

/** Engine identifier ("JointMultiDomainShaping", "SEAD_STRIKE") to readable prose, acronyms kept. */
export function plainLabel(code: string): string {
  return code
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Z])([A-Z][a-z])/g, "$1 $2")
    .split(/[_\s]+/)
    .filter(Boolean)
    .map((w, i) => {
      const up = w.toUpperCase();
      // Acronyms and single letters ("Side A") keep their capitals.
      if (w.length === 1 || ACRONYMS.test(up)) return up;
      return i === 0 ? up.charAt(0) + w.slice(1).toLowerCase() : w.toLowerCase();
    })
    .join(" ");
}

/** Sensitivity factor names in staff wording. */
export const factorName = (raw: string): string =>
  raw.replace("Salvo Pk", "weapon effectiveness (Pk)").replace("Committed Force", "committed force").replace("Readiness", "readiness");

/** Elapsed simulated time in H-hour notation: 3600 gives "H+1:00". */
export function fmtHPlus(seconds: number): string {
  const m = Math.max(0, Math.round(seconds / 60));
  return `H+${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}`;
}

/** 95% Wilson score interval for k successes in n runs; never claims certainty from a finite sample. */
export function wilson95(k: number, n: number): readonly [number, number] {
  if (n <= 0) return [0, 1];
  const z2 = 3.8416;
  const p = k / n;
  const d = 1 + z2 / n;
  const c = (p + z2 / (2 * n)) / d;
  const h = (1.96 * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / d;
  return [k <= 0 ? 0 : Math.max(0, c - h), k >= n ? 1 : Math.min(1, c + h)];
}

export interface OddsLine {
  readonly runs: number;
  readonly lo: number;
  readonly hi: number;
  readonly text: string;
}

/** A probability from n runs, stated as a run frequency with its 95% range. */
export function describeOdds(p: number, n: number): OddsLine {
  const runs = Math.round(p * n);
  const [lo, hi] = wilson95(runs, n);
  return { runs, lo, hi, text: `${runs} of ${n} runs (95% confidence ${pc(lo)} to ${pc(hi)})` };
}

/** Conventional battlefield outcome shares, before the nuclear war-termination rule is applied. */
export function convProbs(sw: CoalitionSweepReportDto): { readonly a: number; readonly s: number; readonly b: number } {
  const c = sw.conventional_outcome_probabilities;
  const src = c && Object.keys(c).length > 0 ? c : sw.regime_probabilities;
  return {
    a: src["SideAConventionalAdvantage"] ?? 0,
    s: src["OperationalStalemate"] ?? 0,
    b: src["SideBConventionalAdvantage"] ?? 0,
  };
}

/** True when the gateway withheld this side under fog of war (SL-13). */
export const sideHidden = (s: LiveSideDto): boolean => s.active_doctrine === "SENSOR_FOW_REDACTED";

export interface BriefInputs {
  readonly nameA: string;
  readonly nameB: string;
  readonly sweep: CoalitionSweepReportDto;
  readonly committedA: number;
  readonly committedB: number;
  readonly live: LiveOutcomeDto | null;
  readonly dataYear: number;
  readonly reference: string;
}

export interface BriefLine {
  readonly head: string;
  readonly body: string;
}

export interface StaffBrief {
  readonly bluf: string;
  readonly tone: "blue" | "red" | "amber";
  readonly lines: readonly BriefLine[];
}

function playthroughLines(i: BriefInputs, live: LiveOutcomeDto): BriefLine[] {
  const sides: readonly (readonly [string, LiveSideDto])[] = [[i.nameA, live.side_a], [i.nameB, live.side_b]];
  const obs = sides.map(([name, s]) =>
    sideHidden(s)
      ? `${name} losses hidden by fog of war (${num(s.lost_hulls)} destroyed in recent engagements)`
      : `${name} lost ${num(s.lost_hulls)} of ${num(s.initial_hulls)} platforms (${shareOf(s.lost_hulls, s.initial_hulls)})`);
  const flot = sides.map(([name, s]) => {
    if (sideHidden(s)) return "";
    const km = Math.abs(s.flot_progress_km);
    return km < 0.5 ? ` ${name} forward line unchanged.` : ` ${name} ${s.flot_progress_km > 0 ? "advanced" : "gave up"} ${km.toFixed(1)} km.`;
  });
  const post = sides.map(([name, s]) =>
    sideHidden(s) ? `${name}: hidden by fog of war` : `${name}: ${plainLabel(s.active_doctrine)}, phase ${plainLabel(s.campaign_phase)}`);
  return [
    {
      head: "Observed in this playthrough",
      body: `To ${fmtHPlus(live.sim_elapsed_seconds)}: ${obs.join("; ")}.${flot.join("")} One playthrough, not a statistical estimate.`,
    },
    { head: "Posture", body: `${post.join(". ")}. Assessment at this point: ${plainLabel(live.simulated_outcome_regime)}.` },
  ];
}

/** Bottom-line-up-front summary in staff-estimate order, built only from engine outputs. */
export function buildStaffBrief(i: BriefInputs): StaffBrief {
  const sw = i.sweep;
  const n = sw.run_count;
  const det = sw.deterrence_summary;
  const { a, s, b } = convProbs(sw);
  const nuclear = det.side_a_nuclear_backed || det.side_b_nuclear_backed;
  const pEsc = det.existential_standoff_probability;
  const runs = (p: number): string => `${Math.round(p * n)} of ${n}`;
  const lead = a >= b && a >= s ? "A" : b >= s ? "B" : "S";

  const first = lead === "S"
    ? `Neither side achieves a conventional decision in ${runs(s)} simulation runs.`
    : `${lead === "A" ? i.nameA : i.nameB} holds the conventional advantage in ${runs(lead === "A" ? a : b)} simulation runs.`;
  const second = !nuclear
    ? " No party is nuclear-backed, so no escalation threshold applies."
    : pEsc >= 0.5
      ? ` In ${runs(pEsc)} runs a nuclear-backed side's losses pass its existential threshold, so the most likely end state is a nuclear-shadow standoff, not a conventional decision.`
      : pEsc > 0
        ? ` ${runs(pEsc)} runs end in a nuclear-shadow standoff instead; treat escalation as the most dangerous outcome.`
        : " No run crosses a nuclear existential threshold.";

  const regimeName = (k: string): string =>
    k === "SideAConventionalAdvantage" ? `${i.nameA} conventional advantage`
      : k === "SideBConventionalAdvantage" ? `${i.nameB} conventional advantage`
        : k === "ExistentialDeterrenceStandoff" ? "Nuclear-shadow standoff (a nuclear-backed side refuses to concede)"
          : "Operational stalemate";
  const top = Object.entries(sw.regime_probabilities).sort((x, y) => y[1] - x[1])[0];
  const thresholds = [
    det.side_a_nuclear_backed ? `Side A ${pc(det.side_a_existential_threshold)}` : "",
    det.side_b_nuclear_backed ? `Side B ${pc(det.side_b_existential_threshold)}` : "",
  ].filter(Boolean).join(", ");

  const pa = sw.side_a_combat_power_mode ?? 0;
  const pb = sw.side_b_combat_power_mode ?? 0;
  const loss = (name: string, q: readonly [number, number, number], c: number): string =>
    `${name}: most likely ${pc(q[1])} of ${num(c)} committed platforms (range ${pc(q[0])} to ${pc(q[2])})`;
  const best = [...sw.rdm_regret_table].sort((x, y) => x.max_regret - y.max_regret)[0];
  const drivers = sw.tornado_bars.slice(0, 3)
    .map((t) => `${factorName(t.parameter_name)} (${Math.round(t.swing_magnitude * 100)} points)`).join("; ");

  return {
    bluf: first + second,
    tone: nuclear && pEsc >= 0.5 ? "amber" : lead === "A" ? "blue" : lead === "B" ? "red" : "amber",
    lines: [
      { head: "Most likely outcome", body: top ? `${regimeName(top[0])}: ${describeOdds(top[1], n).text}.` : "Not available." },
      {
        head: "Most dangerous outcome",
        body: nuclear
          ? `Nuclear-shadow standoff: ${describeOdds(pEsc, n).text}. Triggered when a nuclear-backed side loses more than its existential threshold (${thresholds} of committed force).`
          : "No party is nuclear-backed. The main risk is the severe-case loss level below.",
      },
      {
        head: "Correlation of forces",
        body: pa > 0 && pb > 0
          ? `${(Math.max(pa, pb) / Math.min(pa, pb)).toFixed(1)} : 1 in effective combat power, favouring ${pa >= pb ? i.nameA : i.nameB} (committed force x readiness x weapon effectiveness x coalition interoperability).`
          : `${num(i.committedA)} against ${num(i.committedB)} committed platforms.`,
      },
      {
        head: "Expected losses",
        body: `${loss(i.nameA, sw.side_a_loss_ratio_p10_p50_p90, i.committedA)}. ${loss(i.nameB, sw.side_b_loss_ratio_p10_p50_p90, i.committedB)}. Statistical estimate across ${n} runs.`,
      },
      ...(i.live ? playthroughLines(i, i.live) : []),
      {
        head: "What drives the result",
        body: `${drivers}. Points show how far the balance of combat power moves when that one assumption shifts across its cited range.`,
      },
      {
        head: "Most robust course of action",
        body: best
          ? `${plainLabel(best.strategy_id)}: ${best.description}. Of three stylised Side A options it has the smallest worst-case shortfall across the four futures tested.`
          : "Not available.",
      },
      {
        head: "Confidence and limits",
        body: `Exploratory estimate from ${n} runs on ${i.dataYear} open-source data. It shows what follows from the stated assumptions and is not a prediction. The confidence range covers run-to-run variation only.`,
      },
      { head: "Reference", body: i.reference },
    ],
  };
}

/** Plain-text staff note for pasting into a brief or message. */
export const briefToText = (title: string, b: StaffBrief): string =>
  [`COMMANDER'S SUMMARY: ${title}`, `BLUF: ${b.bluf}`, ...b.lines.map((l) => `${l.head}: ${l.body}`)].join("\n");
