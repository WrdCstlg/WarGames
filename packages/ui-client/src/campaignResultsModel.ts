import type { CountryProfileDto, ServiceBranchKindName } from "@polemos/schemas";
import type { CoalitionRunRecordDto } from "./coalitionApi.js";
import { SERVICE_BRANCH_CATALOG } from "./forceBranchCatalog.js";
import type { CopResponseData, SessionRoleName } from "./wargameClient.js";

export interface SideLossSummary {
  readonly sideLabel: string;
  readonly committedUnits: number;
  readonly lossP10Units: number;
  readonly lossP50Units: number;
  readonly lossP90Units: number;
  readonly survivingP50Units: number;
  readonly lossP10Pct: number;
  readonly lossP50Pct: number;
  readonly lossP90Pct: number;
  readonly liveInitialHulls: number | null;
  readonly liveLostHulls: number | null;
  readonly liveSurvivingHulls: number | null;
}

export interface BranchLossRow {
  readonly branchId: ServiceBranchKindName;
  readonly title: string;
  readonly committedA: number;
  readonly expectedLostA: number;
  readonly survivingA: number;
  readonly committedB: number;
  readonly expectedLostB: number;
  readonly survivingB: number;
}

export interface CountryLossRow {
  readonly iso3: string;
  readonly name: string;
  readonly side: "A" | "B";
  readonly lsg: number;
  readonly committedUnits: number;
  readonly expectedLostP50: number;
  readonly survivingP50: number;
  readonly lossPctP50: number;
}

export interface CampaignResultsSummary {
  readonly sideAVictoryProb: number;
  readonly stalemateProb: number;
  readonly sideBVictoryProb: number;
  readonly escalationStandoffProb: number;
  readonly headlineTitle: string;
  readonly headlineSubtitle: string;
  readonly headlineTone: "blue" | "red" | "amber";
  readonly powerRatioLabel: string;
  readonly exchangeRatioLabel: string;
  readonly sideA: SideLossSummary;
  readonly sideB: SideLossSummary;
  readonly branchRows: readonly BranchLossRow[];
  readonly countryRows: readonly CountryLossRow[];
}

export const fmtPct = (v: number): string => `${(v * 100).toFixed(1)}%`;

function formatSideTitle(isos: readonly string[], byIso: ReadonlyMap<string, string>, fallback: string): string {
  if (isos.length === 0) return fallback;
  const lead = byIso.get(isos[0]!) ?? isos[0]!;
  return isos.length > 1 ? `${lead} + ${isos.length - 1}` : lead;
}

export function buildCampaignResultsSummary(
  run: CoalitionRunRecordDto | null,
  cop: CopResponseData | null,
  countries: readonly CountryProfileDto[],
  role: SessionRoleName,
): CampaignResultsSummary | null {
  if (!run) return null;
  const sw = run.sweep_report;
  const byIso = new Map(countries.map((c) => [c.iso3, c.name]));
  const membersA = run.scenario.sides[0]?.members ?? [];
  const membersB = run.scenario.sides[1]?.members ?? [];
  const nameA = formatSideTitle(membersA, byIso, "Side A");
  const nameB = formatSideTitle(membersB, byIso, "Side B");

  const conv = sw.conventional_outcome_probabilities && Object.keys(sw.conventional_outcome_probabilities).length > 0
    ? sw.conventional_outcome_probabilities
    : sw.regime_probabilities;
  const pA = conv["SideAConventionalAdvantage"] ?? 0;
  const pS = conv["OperationalStalemate"] ?? 0;
  const pB = conv["SideBConventionalAdvantage"] ?? 0;
  const pEsc = sw.deterrence_summary.existential_standoff_probability;

  let headlineTitle = `Contested stalemate (${fmtPct(pS)} stalemate)`;
  let headlineTone: "blue" | "red" | "amber" = "amber";
  if (pA >= pB && pA >= pS && pA >= 0.45) {
    headlineTitle = `Side A conventional advantage (${fmtPct(pA)} victory odds)`;
    headlineTone = "blue";
  } else if (pB > pA && pB >= pS && pB >= 0.45) {
    headlineTitle = `Side B conventional advantage (${fmtPct(pB)} victory odds)`;
    headlineTone = "red";
  }

  const escClause = pEsc >= 0.15
    ? ` Escalation warning: ${fmtPct(pEsc)} risk of nuclear-shadow standoff when losses cross existential thresholds (RAND RR-3144).`
    : " Conventional termination expected below existential nuclear thresholds.";
  const headlineSubtitle = `${nameA} (${fmtPct(pA)}) vs ${nameB} (${fmtPct(pB)}), with ${fmtPct(pS)} operational stalemate across ${sw.run_count} Monte Carlo trials.${escClause}`;

  const allocA = run.allocated_forces.filter((a) => a.faction_id === 1);
  const allocB = run.allocated_forces.filter((a) => a.faction_id === 2);
  const totA = allocA.reduce((s, a) => s + a.allocated_units, 0);
  const totB = allocB.reduce((s, a) => s + a.allocated_units, 0);
  const [a10, a50, a90] = sw.side_a_loss_ratio_p10_p50_p90;
  const [b10, b50, b90] = sw.side_b_loss_ratio_p10_p50_p90;

  const liveUnits = cop ? (cop.truth_units ?? cop.own_units) : [];
  const canSeeSide = (fac: 1 | 2) =>
    role === "WhiteCellAdjudicator" || (role === "BlueCommand" && fac === 1) || (role === "RedCommand" && fac === 2);

  const buildSideLoss = (fac: 1 | 2, lbl: string, tot: number, q: readonly [number, number, number]): SideLossSummary => {
    const l50 = Math.round(tot * q[1]);
    if (!cop || !canSeeSide(fac)) {
      return {
        sideLabel: lbl, committedUnits: tot,
        lossP10Units: Math.round(tot * q[0]), lossP50Units: l50, lossP90Units: Math.round(tot * q[2]),
        survivingP50Units: Math.max(0, tot - l50), lossP10Pct: q[0], lossP50Pct: q[1], lossP90Pct: q[2],
        liveInitialHulls: null, liveLostHulls: null, liveSurvivingHulls: null,
      };
    }
    const facUnits = liveUnits.filter((u) => u.faction_id === fac);
    const initH = facUnits.reduce((s, u) => s + u.initial_hulls, 0);
    const curH = facUnits.reduce((s, u) => s + u.hull_count, 0);
    return {
      sideLabel: lbl, committedUnits: tot,
      lossP10Units: Math.round(tot * q[0]), lossP50Units: l50, lossP90Units: Math.round(tot * q[2]),
      survivingP50Units: Math.max(0, tot - l50), lossP10Pct: q[0], lossP50Pct: q[1], lossP90Pct: q[2],
      liveInitialHulls: initH, liveLostHulls: Math.max(0, initH - curH), liveSurvivingHulls: curH,
    };
  };

  const sideA = buildSideLoss(1, `Side A (${nameA})`, totA, [a10, a50, a90]);
  const sideB = buildSideLoss(2, `Side B (${nameB})`, totB, [b10, b50, b90]);

  const pmA = sw.side_a_combat_power_mode ?? 0;
  const pmB = sw.side_b_combat_power_mode ?? 0;
  const powerRatioLabel = pmA > 0 && pmB > 0
    ? (pmA >= pmB ? `${(pmA / pmB).toFixed(1)} : 1 favoring Side A` : `${(pmB / pmA).toFixed(1)} : 1 favoring Side B`)
    : `${totA.toLocaleString()} vs ${totB.toLocaleString()} committed units`;

  const lossRefA = Math.max(1, sideA.lossP50Units);
  const lossRefB = Math.max(1, sideB.lossP50Units);
  const exchangeRatioLabel = sideB.lossP50Units >= sideA.lossP50Units
    ? `${(lossRefB / lossRefA).toFixed(1)} Side B losses per 1 Side A loss`
    : `${(lossRefA / lossRefB).toFixed(1)} Side A losses per 1 Side B loss`;

  const classToBranch = new Map<string, ServiceBranchKindName>();
  for (const br of SERVICE_BRANCH_CATALOG) for (const cl of br.classes) classToBranch.set(cl.id, br.id);

  const branchRows: BranchLossRow[] = SERVICE_BRANCH_CATALOG.map((br) => {
    const cA = allocA.filter((x) => classToBranch.get(x.equipment_class) === br.id).reduce((s, x) => s + x.allocated_units, 0);
    const cB = allocB.filter((x) => classToBranch.get(x.equipment_class) === br.id).reduce((s, x) => s + x.allocated_units, 0);
    const lA = Math.round(cA * a50);
    const lB = Math.round(cB * b50);
    return {
      branchId: br.id, title: br.shortTitle,
      committedA: cA, expectedLostA: lA, survivingA: Math.max(0, cA - lA),
      committedB: cB, expectedLostB: lB, survivingB: Math.max(0, cB - lB),
    };
  });

  const buildCountryRows = (isos: readonly string[], side: "A" | "B", allocs: typeof allocA, p50: number): CountryLossRow[] =>
    isos.map((iso) => {
      const cu = allocs.filter((x) => x.iso3 === iso).reduce((s, x) => s + x.allocated_units, 0);
      const lost = Math.round(cu * p50);
      return {
        iso3: iso, name: byIso.get(iso) ?? iso, side,
        lsg: run.boulding_lsg_by_iso3[iso] ?? 1,
        committedUnits: cu, expectedLostP50: lost, survivingP50: Math.max(0, cu - lost), lossPctP50: p50,
      };
    });

  const countryRows = [...buildCountryRows(membersA, "A", allocA, a50), ...buildCountryRows(membersB, "B", allocB, b50)];

  return {
    sideAVictoryProb: pA, stalemateProb: pS, sideBVictoryProb: pB, escalationStandoffProb: pEsc,
    headlineTitle, headlineSubtitle, headlineTone, powerRatioLabel, exchangeRatioLabel,
    sideA, sideB, branchRows, countryRows,
  };
}
