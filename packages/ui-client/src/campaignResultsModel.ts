import type { CountryProfileDto } from "@polemos/schemas";
import type { CoalitionRunRecordDto } from "./coalitionApi.js";
import { buildStaffBrief, convProbs, type BriefInputs, type StaffBrief } from "./staffBriefModel.js";
import type { CopResponseData, LiveOutcomeDto } from "./wargameClient.js";

export interface SideLossSummary {
  readonly label: string;
  /** Platforms (tanks, aircraft, ships) committed to the theater; never formations. */
  readonly committed: number;
  /** Share of committed platforms lost: favourable case, most likely, severe case (10th, 50th, 90th percentile). */
  readonly q: readonly [number, number, number];
}

/** A country's pro-rata share of its side's most likely loss. The campaign model does not resolve losses by country. */
export interface CountryLossRow {
  readonly iso3: string;
  readonly name: string;
  readonly side: "A" | "B";
  readonly lsg: number;
  readonly committed: number;
  readonly lostMid: number;
}

export interface CampaignResultsSummary {
  readonly title: string;
  readonly runCount: number;
  readonly pA: number;
  readonly pS: number;
  readonly pB: number;
  readonly pEsc: number;
  readonly sideA: SideLossSummary;
  readonly sideB: SideLossSummary;
  readonly countryRows: readonly CountryLossRow[];
  /** Observed playthrough for this run, or null when the gateway does not report one. */
  readonly live: LiveOutcomeDto | null;
  readonly inputs: BriefInputs;
  readonly brief: StaffBrief;
}

export const fmtPct = (v: number): string => `${Math.round(v * 100)}%`;

function formatSideTitle(isos: readonly string[], byIso: ReadonlyMap<string, string>, fallback: string): string {
  if (isos.length === 0) return fallback;
  const lead = byIso.get(isos[0]!) ?? isos[0]!;
  return isos.length > 1 ? `${lead} + ${isos.length - 1}` : lead;
}

export function buildCampaignResultsSummary(
  run: CoalitionRunRecordDto | null,
  cop: CopResponseData | null,
  countries: readonly CountryProfileDto[],
): CampaignResultsSummary | null {
  if (!run) return null;
  const sw = run.sweep_report;
  const byIso = new Map(countries.map((c) => [c.iso3, c.name]));
  const year = run.scenario.as_of_year;
  const sides = ([1, 2] as const).map((fac, idx) => {
    const members = run.scenario.sides[idx]?.members ?? [];
    const allocs = run.allocated_forces.filter((a) => a.faction_id === fac);
    const q = fac === 1 ? sw.side_a_loss_ratio_p10_p50_p90 : sw.side_b_loss_ratio_p10_p50_p90;
    const side: "A" | "B" = fac === 1 ? "A" : "B";
    const name = formatSideTitle(members, byIso, `Side ${side}`);
    return {
      name,
      loss: { label: `Side ${side} (${name})`, committed: allocs.reduce((s, a) => s + a.allocated_units, 0), q },
      rows: members.map((iso): CountryLossRow => {
        const committed = allocs.filter((x) => x.iso3 === iso).reduce((s, x) => s + x.allocated_units, 0);
        const cq = sw.country_loss_quantiles?.find((c) => c.iso3 === iso && c.side_index === idx);
        return {
          iso3: iso, name: byIso.get(iso) ?? iso, side, lsg: run.boulding_lsg_by_iso3[iso] ?? 1,
          committed, lostMid: cq ? cq.lost_hulls_p10_p50_p90[1] : Math.round(committed * q[1]),
        };
      }),
    };
  });
  const [a, b] = [sides[0]!, sides[1]!];
  const conv = convProbs(sw);
  // The gateway world is shared: only trust the live picture when it belongs to this run.
  const live = cop && cop.run_id === run.run_id ? cop.live_outcome ?? null : null;
  const inputs: BriefInputs = {
    nameA: a.name, nameB: b.name, sweep: sw, committedA: a.loss.committed, committedB: b.loss.committed, live, dataYear: year,
    reference: `Run ${run.run_id}; ${year} data snapshot ${run.snapshot_sha256_hex.slice(0, 12)}; replication number ${run.scenario.master_seed}; ${sw.run_count} runs`,
  };
  return {
    title: `${a.name} vs ${b.name} (${year} data)`,
    runCount: sw.run_count,
    pA: conv.a, pS: conv.s, pB: conv.b, pEsc: sw.deterrence_summary.existential_standoff_probability,
    sideA: a.loss, sideB: b.loss, countryRows: [...a.rows, ...b.rows],
    live, inputs, brief: buildStaffBrief(inputs),
  };
}
