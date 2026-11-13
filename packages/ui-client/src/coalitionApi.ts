import type {
  AggregateEquipmentClassName,
  CoalitionScenarioDto,
  CoalitionSideSpecDto,
  CountryProfileDto,
  DatasetManifestEntryDto,
  DeterrencePostureKindName,
  ForceInventoryDto,
  SessionPurposeKindName,
  SourcedValueDto,
} from "@polemos/schemas";
import type { SessionRoleName } from "./wargameClient.js";

export const EQUIPMENT_CLASSES: readonly AggregateEquipmentClassName[] = [
  "MainBattleTank", "InfantryFightingVehicleApc", "SelfPropelledArtillery", "MultipleLaunchRocketSystem",
  "ShortMediumRangeSam", "LongRangeSam", "MultiroleFighter", "StrikeBomberConventional",
  "AttackHelicopter", "AewAndIsrAircraft", "TankerTransportAircraft", "AircraftCarrier",
  "CruiserDestroyer", "FrigateCorvette", "AttackSubmarineDiesel", "AttackSubmarineNuclearPowered",
] as const;

export const SESSION_PURPOSES: readonly SessionPurposeKindName[] = [
  "SystemExploration", "Innovation", "AlternativeConditions", "Evaluation",
] as const;

export interface OpenIndexWeightsDto {
  readonly gdp_weight: number; readonly population_weight: number; readonly personnel_weight: number;
  readonly expenditure_weight: number; readonly readiness_weight: number; readonly mobilization_weight: number;
}

export interface CountryBalanceRowDto {
  readonly iso3: string; readonly name: string; readonly as_of_year: number;
  readonly deterrence_posture: DeterrencePostureKindName; readonly existential_threat_threshold: number;
  readonly tellis_resources_score: number; readonly tellis_performance_score: number; readonly tellis_military_score: number;
  readonly cinc_or_proxy_share: number; readonly open_composite_score: number;
}

export interface FlashpointDyadDto {
  readonly dyad_id: string; readonly title: string; readonly theater_ref: string;
  readonly side_a_iso3: readonly string[]; readonly side_b_iso3: readonly string[];
  readonly source_id: string; readonly locator: string;
}

export interface AllianceHintDto {
  readonly alliance_id: string; readonly name: string;
  readonly members_iso3: readonly string[]; readonly source_id: string;
}

export interface CountriesListRespDto {
  readonly as_of_year: number;
  readonly available_years: readonly number[];
  readonly snapshot_sha256_hex: string;
  readonly weights_used: OpenIndexWeightsDto;
  readonly countries: readonly CountryProfileDto[];
  readonly balance_rows: readonly CountryBalanceRowDto[];
  readonly flashpoint_dyads: readonly FlashpointDyadDto[];
  readonly alliance_hints: readonly AllianceHintDto[];
}

export interface CountryDetailRespDto {
  readonly profile: CountryProfileDto;
  readonly inventory: ForceInventoryDto;
  readonly balance: CountryBalanceRowDto;
}

export interface LocalDatasetReceiptDto {
  readonly dataset_id: string;
  readonly file_name: string;
  readonly sha256_hex: string;
  readonly row_count: number;
}

export interface SourcesCatalogRespDto {
  readonly selection_rule: string;
  readonly snapshot_sha256_2025: string;
  readonly snapshot_sha256_2021: string;
  readonly manifest: {
    readonly manifest_version: string;
    readonly generated_at: string;
    readonly selection_rule: string;
    readonly datasets: readonly DatasetManifestEntryDto[];
  };
  readonly local_receipts: readonly LocalDatasetReceiptDto[];
}

export interface AssumptionLedgerEntryDto {
  readonly entry_id: string;
  readonly seq: number;
  readonly actor_role: string;
  readonly category: string;
  readonly parameter_path: string;
  readonly summary: string;
  readonly rationale: string;
  readonly sourced_value?: SourcedValueDto;
}

export interface AllocatedFrontForceDto {
  readonly side_id: string;
  readonly faction_id: number;
  readonly iso3: string;
  readonly front_id: string;
  readonly equipment_class: AggregateEquipmentClassName;
  readonly national_inventory: number;
  readonly allocated_units: number;
  readonly effective_ready_units: number;
}

export interface ValidateCoalitionRespDto {
  readonly valid: boolean;
  readonly as_of_year: number;
  readonly snapshot_sha256_hex: string;
  readonly allocated_forces: readonly AllocatedFrontForceDto[];
  readonly total_allocated_units: number;
}

export interface SensitivityTornadoBarDto {
  readonly parameter_name: string;
  readonly low_metric: number;
  readonly base_metric: number;
  readonly high_metric: number;
  readonly swing_magnitude: number;
}

export interface RdmStrategyRowDto {
  readonly strategy_id: string;
  readonly description: string;
  readonly utility_by_future: Readonly<Record<string, number>>;
  readonly max_regret: number;
  readonly mean_regret: number;
}

export interface CoalitionSweepReportDto {
  readonly exploratory_notice: string;
  readonly run_count: number;
  readonly regime_probabilities: Readonly<Record<string, number>>;
  readonly side_a_loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly side_b_loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly deterrence_summary: {
    readonly side_a_nuclear_backed: boolean;
    readonly side_b_nuclear_backed: boolean;
    readonly side_a_existential_threshold: number;
    readonly side_b_existential_threshold: number;
    readonly existential_standoff_probability: number;
    readonly mean_escalation_shadow_index: number;
    readonly p90_escalation_shadow_index: number;
    readonly deterrence_mechanism_note: string;
  };
  readonly tornado_bars: readonly SensitivityTornadoBarDto[];
  readonly rdm_regret_table: readonly RdmStrategyRowDto[];
}

export interface CoalitionRunRecordDto {
  readonly run_id: string;
  readonly scenario: CoalitionScenarioDto;
  readonly campaign_ticks: number;
  readonly mc_runs: number;
  readonly enable_extended_umbrella: boolean;
  readonly final_state_sha256: string;
  readonly snapshot_sha256_hex: string;
  readonly allocated_forces: readonly AllocatedFrontForceDto[];
  readonly boulding_lsg_by_iso3: Readonly<Record<string, number>>;
  readonly sweep_report: CoalitionSweepReportDto;
  readonly assumption_ledger_snapshot: readonly AssumptionLedgerEntryDto[];
  readonly aar_markdown: string;
}

export interface ReplicationPackageDto {
  readonly package_version: string;
  readonly run_id: string;
  readonly scenario: CoalitionScenarioDto;
  readonly campaign_ticks: number;
  readonly mc_runs: number;
  readonly enable_extended_umbrella: boolean;
  readonly rflex_modifiers: Record<string, unknown>;
  readonly tier_a_overrides_json: readonly string[];
  readonly bundled_snapshot_sha256_hex: string;
  readonly local_dataset_receipts: readonly Record<string, unknown>[];
  readonly assumption_ledger: readonly AssumptionLedgerEntryDto[];
  readonly expected_final_state_sha256: string;
  readonly aar_markdown: string;
}

export interface ReplicationVerifyRespDto {
  readonly bit_identical: boolean;
  readonly reproduced_final_state_sha256: string;
  readonly expected_final_state_sha256: string;
}

async function reqJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, init);
  const json = (await res.json()) as { data?: T; message?: string; code?: string };
  if (!res.ok || json.data === undefined) {
    throw new Error(json.message ?? json.code ?? `HTTP ${res.status}`);
  }
  return json.data;
}

export const fetchCountries = (gw: string, role: SessionRoleName, year: number, w: OpenIndexWeightsDto) =>
  reqJson<CountriesListRespDto>(
    `${gw}/api/v1/countries?role=${role}&as_of_year=${year}&w_gdp=${w.gdp_weight}&w_pop=${w.population_weight}&w_per=${w.personnel_weight}&w_mex=${w.expenditure_weight}&w_rdy=${w.readiness_weight}&w_mob=${w.mobilization_weight}`,
  );

export const fetchCountryDetail = (gw: string, role: SessionRoleName, iso3: string, year: number) =>
  reqJson<CountryDetailRespDto>(`${gw}/api/v1/countries/${encodeURIComponent(iso3)}?role=${role}&as_of_year=${year}`);

export const fetchSourcesCatalog = (gw: string, role: SessionRoleName) =>
  reqJson<SourcesCatalogRespDto>(`${gw}/api/v1/sources?role=${role}`);

export const fetchLedger = (gw: string, role: SessionRoleName) =>
  reqJson<readonly AssumptionLedgerEntryDto[]>(`${gw}/api/v1/ledger?role=${role}`);

export const postValidateCoalition = (
  gw: string,
  role: SessionRoleName,
  body: { as_of_year: number; sides: readonly CoalitionSideSpecDto[]; neutrals: readonly string[]; tier_a_inventories_json: readonly string[] },
) => reqJson<ValidateCoalitionRespDto>(`${gw}/api/v1/coalitions/validate?role=${role}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

export const postLaunchCoalition = (gw: string, role: SessionRoleName, body: Record<string, unknown>) =>
  reqJson<CoalitionRunRecordDto>(`${gw}/api/v1/scenarios/coalition?role=${role}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

export const postRflexOverride = (gw: string, role: SessionRoleName, body: { target_scope: string; override_value: SourcedValueDto; rationale: string }) =>
  reqJson<AssumptionLedgerEntryDto>(`${gw}/api/v1/adjudication/override?role=${role}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

export const fetchReplicationPackage = (gw: string, role: SessionRoleName, runId: string) =>
  reqJson<ReplicationPackageDto>(`${gw}/api/v1/runs/${encodeURIComponent(runId)}/replication-package?role=${role}`);

export const postReplicateRun = (gw: string, role: SessionRoleName, pkg: ReplicationPackageDto) =>
  reqJson<ReplicationVerifyRespDto>(`${gw}/api/v1/runs/replicate?role=${role}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(pkg) });
