import type {
  AggregateEquipmentClassName,
  CoalitionSideSpecDto,
  CountryProfileDto,
  ServiceBranchKindName,
} from "@polemos/schemas";
import { buildAnalystSv } from "./AcademicDrawerModal.js";
import {
  fetchCountryDetail,
  type CoherentAutoPlanRespDto,
  type CountryDetailRespDto,
} from "./coalitionApi.js";
import type { UnfoldTickSample } from "./CommandOutcomesDeck.js";
import type { BranchAutoLocks } from "./CommandSetupRail.js";
import { SERVICE_BRANCH_CATALOG } from "./forceBranchCatalog.js";
import type { ForceShareMap } from "./StepForcesPanel.js";
import type { CopResponseData, SessionRoleName, TheaterDescriptorDto } from "./wargameClient.js";

export const ALL_BRANCHES_AUTO: BranchAutoLocks = {
  GroundForces: true,
  AirForce: true,
  NavalForces: true,
  JointEnablers: true,
};

export function mergeAutoBranchShares(
  prev: ForceShareMap,
  incoming: Readonly<Record<AggregateEquipmentClassName, number>>,
  locks: BranchAutoLocks,
): ForceShareMap {
  const next: Record<AggregateEquipmentClassName, number> = { ...prev };
  for (const b of SERVICE_BRANCH_CATALOG) {
    if (!locks[b.id]) continue;
    for (const cl of b.classes) {
      const val = incoming[cl.id];
      if (typeof val === "number") next[cl.id] = val;
    }
  }
  return next;
}

export function setManualBranchShares(
  prev: ForceShareMap,
  branch: ServiceBranchKindName,
  share: number,
): ForceShareMap {
  const next: Record<AggregateEquipmentClassName, number> = { ...prev };
  const classes = SERVICE_BRANCH_CATALOG.find((b) => b.id === branch)?.classes ?? [];
  for (const cl of classes) next[cl.id] = share;
  return next;
}

export function sampleCopTick(cop: CopResponseData): UnfoldTickSample {
  const units = cop.truth_units ?? cop.own_units;
  const sideAHulls = units.filter((u) => u.faction_id === 1).reduce((a, u) => a + u.hull_count, 0);
  const sideBHulls = units.filter((u) => u.faction_id === 2).reduce((a, u) => a + u.hull_count, 0);
  const rawReadiness =
    units.length > 0 ? units.reduce((a, u) => a + u.readiness_pct, 0) / units.length : 1;
  const meanReadiness = rawReadiness <= 1 ? rawReadiness * 100 : rawReadiness;
  return {
    tick: cop.tick_index,
    elapsedS: cop.sim_elapsed_seconds ?? null,
    sideAHulls,
    sideBHulls,
    ownLosses: cop.own_losses,
    confirmedKills: cop.confirmed_enemy_kills,
    meanReadiness,
  };
}

export async function buildCoalitionSidesPayload(
  gw: string,
  role: SessionRoleName,
  asOfYear: number,
  frontId: string,
  sideA: readonly string[],
  sideB: readonly string[],
  sideAShares: ForceShareMap,
  sideBShares: ForceShareMap,
  detailsCache: ReadonlyMap<string, CountryDetailRespDto>,
): Promise<readonly CoalitionSideSpecDto[]> {
  const all = [...new Set([...sideA, ...sideB])];
  const fetched = await Promise.all(
    all.map((iso) => detailsCache.get(iso) ?? fetchCountryDetail(gw, role, iso, asOfYear)),
  );
  const byIso = new Map(fetched.map((d) => [d.profile.iso3, d]));
  const mk = (
    side_id: string,
    name: string,
    faction_id: number,
    members: readonly string[],
    shares: ForceShareMap,
  ): CoalitionSideSpecDto => ({
    side_id,
    name,
    faction_id,
    lead_nation: members[0] ?? "USA",
    members,
    commitments: members.flatMap((iso3) =>
      (byIso.get(iso3)?.inventory.entries ?? []).map((e) => ({
        iso3,
        front_id: frontId,
        equipment_class: e.equipment_class,
        committed_share: Number((shares[e.equipment_class] ?? 0.35).toFixed(2)),
      })),
    ),
    interoperability_factor: buildAnalystSv(0.88, 0.76, 0.96, "Coalition C2 interoperability"),
    will_to_fight_breakpoint: buildAnalystSv(0.38, 0.26, 0.52, "Operational force-loss breakpoint"),
  });
  return [
    mk("side_a", "Coalition Side A", 1, sideA, sideAShares),
    mk("side_b", "Coalition Side B", 2, sideB, sideBShares),
  ];
}

/** Engine callsign "BLR-CLS-MBT-3001" read as "BLR MBT"; munition "SKU-AGM88" read as "AGM88". */
export const shortCallsign = (raw: string): string =>
  raw.replace("-CLS-", " ").replace(/^SKU-/, "").replace(/-\d+$/, "");

export const ARCHETYPE_LABELS: Readonly<Record<string, string>> = {
  CONTINENTAL_COMBINED_ARMS: "Continental combined arms",
  MARITIME_ARCHIPELAGIC_STRIKE: "Maritime & archipelagic strike",
  EXPEDITIONARY_LITTORAL_POWER_PROJECTION: "Expeditionary power projection",
  HIGH_ALTITUDE_MOUNTAIN_ATTRITION: "Mountain & high-altitude defense",
  INTEGRATED_AIR_MISSILE_SHIELD: "Integrated air & missile defense",
};

export function formatPlainArchetype(raw: string): string {
  return ARCHETYPE_LABELS[raw] ?? raw.toLowerCase().replace(/_/g, " ");
}

export function summarizeAutoPlanToast(plan: CoherentAutoPlanRespDto): string {
  const post = plan.resolved_posture.posture === "CoreSecurityCompetition" ? "Core region" : "Periphery expeditionary";
  return `Auto-select updated (${post}): ${plan.side_a_iso3.join("+")} vs ${plan.side_b_iso3.join("+")} in ${plan.resolved_posture.resolved_theater.name}.`;
}

export function formatLiveScenarioSummary(
  sideA: readonly string[],
  sideB: readonly string[],
  countries: readonly CountryProfileDto[],
  theaterName: string | undefined,
  autoTheater: boolean,
  asOfYear: number,
  runId?: string,
): string {
  const byIso = new Map(countries.map((c) => [c.iso3, c.name]));
  const fmtSide = (list: readonly string[], fallback: string) => {
    if (list.length === 0) return fallback;
    const lead = byIso.get(list[0]!) ?? list[0]!;
    return list.length > 1 ? `${lead} + ${list.length - 1}` : lead;
  };
  const th = theaterName ? `${theaterName}${autoTheater ? " (auto)" : ""}` : "Select parties";
  const runTag = runId ? ` -- Run ${runId}` : "";
  return `${fmtSide(sideA, "No Side A")} vs ${fmtSide(sideB, "No Side B")} -- ${th} -- ${asOfYear === 2021 ? "2021 backcast" : `${asOfYear} data`}${runTag}`;
}

export function buildStandbyPreviewCop(
  role: SessionRoleName,
  theater: TheaterDescriptorDto | undefined,
): CopResponseData | null {
  if (!theater) return null;
  return {
    run_id: "standby-preview",
    tick_index: 0,
    role,
    filter_mode: role === "WhiteCellAdjudicator" ? "WhiteCellGroundTruth" : "FactionSensorFiltered",
    state_sha256_hex: "0".repeat(64),
    theater,
    own_units: [],
    ...(role === "WhiteCellAdjudicator" ? { truth_units: [] } : {}),
    sensor_tracks: [],
    bda_feed: [],
    recent_salvos: [],
    own_losses: 0,
    confirmed_enemy_kills: 0,
  };
}
