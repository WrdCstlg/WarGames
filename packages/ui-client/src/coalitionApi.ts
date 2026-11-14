import type {
  AggregateEquipmentClassName, CoalitionScenarioDto, CoalitionSideSpecDto, CountryProfileDto,
  DatasetManifestEntryDto, DeterrencePostureKindName, ForceInventoryDto, ServiceBranchKindName,
  SessionPurposeKindName, SourcedValueDto, TheaterEngagementPostureName,
} from "@polemos/schemas";
import type { SessionRoleName, TheaterDescriptorDto } from "./wargameClient.js";

export const EQUIPMENT_CLASSES: readonly AggregateEquipmentClassName[] = [
  "MainBattleTank", "InfantryFightingVehicleApc", "MotorizedLightInfantry", "SelfPropelledArtillery", "MultipleLaunchRocketSystem",
  "ShortMediumRangeSam", "LongRangeSam", "ConventionalTheaterMissileEw",
  "MultiroleFighter", "StrikeBomberConventional", "AttackHelicopter", "ArmedUcavDroneWing", "AewAndIsrAircraft", "TankerTransportAircraft",
  "AircraftCarrier", "CruiserDestroyer", "FrigateCorvette", "AmphibiousSealiftShip", "AttackSubmarineDiesel", "AttackSubmarineNuclearPowered",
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
  readonly dyad_id: string; readonly theater_ref: string;
  readonly side_a_hint: readonly string[]; readonly side_b_hint: readonly string[];
  readonly neutral_hint: readonly string[];
}

export interface AllianceHintDto {
  readonly iso3_a: string; readonly iso3_b: string;
  readonly defense_pact: boolean; readonly neutrality_pact: boolean;
  readonly source_id: string; readonly as_of_year: number;
}

export interface CountriesListRespDto {
  readonly as_of_year: number; readonly available_years: readonly number[]; readonly snapshot_sha256_hex: string;
  readonly weights_used: OpenIndexWeightsDto; readonly countries: readonly CountryProfileDto[];
  readonly balance_rows: readonly CountryBalanceRowDto[]; readonly flashpoint_dyads: readonly FlashpointDyadDto[];
  readonly alliance_hints: readonly AllianceHintDto[];
}

export interface CountryDetailRespDto {
  readonly profile: CountryProfileDto; readonly inventory: ForceInventoryDto; readonly balance: CountryBalanceRowDto;
}

export interface LocalDatasetReceiptDto {
  readonly dataset_id: string; readonly source_version: string; readonly license_tier: string;
  readonly sha256_hex: string; readonly imported_rows: number; readonly download_instructions: string;
}

export interface LocalDatasetStatusItemDto {
  readonly dataset_id: string; readonly expected_filename: string; readonly present: boolean;
  readonly official_download_url: string; readonly receipt?: LocalDatasetReceiptDto;
}

export interface VerifyLocalSourcesRespDto {
  readonly checked_directory: string; readonly updated_snapshot_sha256_2025: string;
  readonly status_items: readonly LocalDatasetStatusItemDto[];
  readonly extended_status_items?: readonly LocalDatasetStatusItemDto[];
}

export interface GeneratedDyadTheaterRespDto {
  readonly theater: TheaterDescriptorDto; readonly frontline_side_a_iso3: string; readonly frontline_side_b_iso3: string;
  readonly geodesic_distance_km: number; readonly initial_azimuth_deg: number;
  readonly bbox_min_lat_lon_max_lat_lon: readonly [number, number, number, number];
  readonly boulding_lsg_by_iso3: Readonly<Record<string, number>>;
}

export interface MemberTheaterRoleDto {
  readonly iso3: string; readonly faction_id: number; readonly distance_to_theater_km: number;
  readonly is_local_homeland: boolean; readonly boulding_lsg: number;
}

export interface SidePostureDiagnosticDto {
  readonly faction_id: number; readonly side_id: string; readonly has_local_homeland_member: boolean;
  readonly pre_cap_heavy_ground_units: number; readonly post_cap_heavy_ground_units: number;
  readonly expeditionary_lift_capacity: number; readonly breakpoint_multiplier: number;
  readonly homeland_deterrence_active: boolean;
}

export interface ResolvedTheaterPostureRespDto {
  readonly requested_theater_ref: string; readonly resolved_theater: TheaterDescriptorDto;
  readonly primary_security_competition_theater_id: string; readonly primary_security_competition_theater_name: string;
  readonly posture: TheaterEngagementPostureName; readonly rationale: string;
  readonly members: readonly MemberTheaterRoleDto[]; readonly boulding_lsg_by_iso3: Readonly<Record<string, number>>;
}

export interface SourcesCatalogRespDto {
  readonly selection_rule: string; readonly snapshot_sha256_2025: string; readonly snapshot_sha256_2021: string;
  readonly manifest: {
    readonly manifest_version: string; readonly generated_at: string; readonly selection_rule: string;
    readonly datasets: readonly DatasetManifestEntryDto[];
  };
  readonly local_receipts: readonly LocalDatasetReceiptDto[];
}

export interface AssumptionLedgerEntryDto {
  readonly entry_id: string; readonly seq: number; readonly actor_role: string; readonly category: string;
  readonly parameter_path: string; readonly summary: string; readonly rationale: string;
  readonly sourced_value?: SourcedValueDto;
}

export interface AllocatedFrontForceDto {
  readonly faction_id: number; readonly side_id: string; readonly iso3: string; readonly front_id: string;
  readonly equipment_class: AggregateEquipmentClassName; readonly platform_label: string;
  readonly available_ready_units: number; readonly allocated_units: number;
}

export interface ValidateCoalitionRespDto {
  readonly valid: boolean; readonly as_of_year: number; readonly snapshot_sha256_hex: string;
  readonly allocated_forces: readonly AllocatedFrontForceDto[]; readonly total_allocated_units: number;
}

export interface SensitivityTornadoBarDto {
  readonly parameter_name: string; readonly low_metric: number; readonly base_metric: number;
  readonly high_metric: number; readonly swing_magnitude: number;
}

export interface RdmStrategyRowDto {
  readonly strategy_id: string; readonly description: string;
  readonly utility_by_future: Readonly<Record<string, number>>;
  readonly max_regret: number; readonly mean_regret: number;
}

export interface CoalitionSweepReportDto {
  readonly exploratory_notice: string; readonly run_count: number;
  readonly regime_probabilities: Readonly<Record<string, number>>;
  readonly conventional_outcome_probabilities?: Readonly<Record<string, number>>;
  readonly side_a_combat_power_mode?: number; readonly side_b_combat_power_mode?: number;
  readonly side_a_loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly side_b_loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly deterrence_summary: {
    readonly side_a_nuclear_backed: boolean; readonly side_b_nuclear_backed: boolean;
    readonly side_a_existential_threshold: number; readonly side_b_existential_threshold: number;
    readonly existential_standoff_probability: number; readonly mean_escalation_shadow_index: number;
    readonly p90_escalation_shadow_index: number; readonly deterrence_mechanism_note: string;
  };
  readonly tornado_bars: readonly SensitivityTornadoBarDto[];
  readonly rdm_regret_table: readonly RdmStrategyRowDto[];
}

export interface CoalitionRunRecordDto {
  readonly run_id: string; readonly scenario: CoalitionScenarioDto;
  readonly campaign_ticks: number; readonly mc_runs: number; readonly enable_extended_umbrella: boolean;
  readonly final_state_sha256: string; readonly snapshot_sha256_hex: string;
  readonly allocated_forces: readonly AllocatedFrontForceDto[];
  readonly boulding_lsg_by_iso3: Readonly<Record<string, number>>;
  readonly sweep_report: CoalitionSweepReportDto;
  readonly assumption_ledger_snapshot: readonly AssumptionLedgerEntryDto[];
  readonly aar_markdown: string;
  readonly theater_posture?: TheaterEngagementPostureName;
  readonly primary_security_competition_theater_id?: string;
  readonly posture_rationale?: string;
  readonly side_posture_diagnostics?: readonly SidePostureDiagnosticDto[];
}

export interface ReplicationPackageDto {
  readonly package_version: string; readonly run_id: string; readonly scenario: CoalitionScenarioDto;
  readonly campaign_ticks: number; readonly mc_runs: number; readonly enable_extended_umbrella: boolean;
  readonly rflex_modifiers: Record<string, unknown>; readonly tier_a_overrides_json: readonly string[];
  readonly bundled_snapshot_sha256_hex: string; readonly local_dataset_receipts: readonly Record<string, unknown>[];
  readonly assumption_ledger: readonly AssumptionLedgerEntryDto[]; readonly expected_final_state_sha256: string;
  readonly aar_markdown: string;
}

export interface ReplicationVerifyRespDto {
  readonly bit_identical: boolean; readonly reproduced_final_state_sha256: string; readonly expected_final_state_sha256: string;
}

export interface CoherentAutoPlanReqDto {
  readonly as_of_year: number; readonly focus_iso3: string;
  readonly auto_belligerents: boolean; readonly complete_allies?: boolean;
  readonly current_side_a: readonly string[];
  readonly current_side_b: readonly string[]; readonly current_neutrals: readonly string[];
  readonly auto_theater: boolean; readonly current_theater_ref: string;
  readonly auto_force_branches: readonly ServiceBranchKindName[]; readonly auto_run_params: boolean;
}

export interface CoherentAutoPlanRespDto {
  readonly as_of_year: number; readonly focus_iso3: string;
  readonly side_a_iso3: readonly string[]; readonly side_b_iso3: readonly string[]; readonly neutrals_iso3: readonly string[];
  readonly theater_ref: string; readonly resolved_posture: ResolvedTheaterPostureRespDto;
  readonly theater_domain_archetype: string;
  readonly side_a_class_shares: Readonly<Record<AggregateEquipmentClassName, number>>;
  readonly side_b_class_shares: Readonly<Record<AggregateEquipmentClassName, number>>;
  readonly side_a_branch_shares: Readonly<Record<ServiceBranchKindName, number>>;
  readonly side_b_branch_shares: Readonly<Record<ServiceBranchKindName, number>>;
  readonly enable_extended_umbrella: boolean; readonly campaign_horizon_ticks: number;
  readonly mc_runs: number; readonly master_seed: number; readonly session_purpose: SessionPurposeKindName;
  readonly rationale_bullets: readonly string[];
}

export class GatewayApiError extends Error {
  readonly code: string; readonly status: number;
  constructor(status: number, code: string, message: string) { super(message); this.status = status; this.code = code; }
}

async function reqJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, init);
  const json = (await res.json()) as { data?: T; message?: string; code?: string };
  if (!res.ok || json.data === undefined) throw new GatewayApiError(res.status, json.code ?? `HTTP_${res.status}`, json.message ?? json.code ?? `HTTP ${res.status}`);
  return json.data;
}

const postJson = <T>(url: string, body: unknown) =>
  reqJson<T>(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

export const fetchCountries = (gw: string, role: SessionRoleName, year: number, w: OpenIndexWeightsDto) =>
  reqJson<CountriesListRespDto>(`${gw}/api/v1/countries?role=${role}&as_of_year=${year}&w_gdp=${w.gdp_weight}&w_pop=${w.population_weight}&w_per=${w.personnel_weight}&w_mex=${w.expenditure_weight}&w_rdy=${w.readiness_weight}&w_mob=${w.mobilization_weight}`);
export const fetchCountryDetail = (gw: string, role: SessionRoleName, iso3: string, year: number) =>
  reqJson<CountryDetailRespDto>(`${gw}/api/v1/countries/${encodeURIComponent(iso3)}?role=${role}&as_of_year=${year}`);
export const fetchSourcesCatalog = (gw: string, role: SessionRoleName) => reqJson<SourcesCatalogRespDto>(`${gw}/api/v1/sources?role=${role}`);
export const fetchLedger = (gw: string, role: SessionRoleName) => reqJson<readonly AssumptionLedgerEntryDto[]>(`${gw}/api/v1/ledger?role=${role}`);
export const postValidateCoalition = (gw: string, role: SessionRoleName, body: { as_of_year: number; sides: readonly CoalitionSideSpecDto[]; neutrals: readonly string[]; tier_a_inventories_json: readonly string[] }) =>
  postJson<ValidateCoalitionRespDto>(`${gw}/api/v1/coalitions/validate?role=${role}`, body);
export const postLaunchCoalition = (gw: string, role: SessionRoleName, body: Record<string, unknown>) =>
  postJson<CoalitionRunRecordDto>(`${gw}/api/v1/scenarios/coalition?role=${role}`, body);
export const postRflexOverride = (gw: string, role: SessionRoleName, body: { target_scope: string; override_value: SourcedValueDto; rationale: string }) =>
  postJson<AssumptionLedgerEntryDto>(`${gw}/api/v1/adjudication/override?role=${role}`, body);
export const postGenerateDyadTheater = (gw: string, role: SessionRoleName, body: { as_of_year: number; side_a_iso3: readonly string[]; side_b_iso3: readonly string[] }) =>
  postJson<GeneratedDyadTheaterRespDto>(`${gw}/api/v1/theaters/generate?role=${role}`, body);
export const postResolveTheaterPosture = (gw: string, role: SessionRoleName, body: { as_of_year: number; side_a_iso3: readonly string[]; side_b_iso3: readonly string[]; requested_theater_ref: string }) =>
  postJson<ResolvedTheaterPostureRespDto>(`${gw}/api/v1/theaters/resolve-posture?role=${role}`, body);
export const postVerifyLocalSources = (gw: string, role: SessionRoleName) =>
  reqJson<VerifyLocalSourcesRespDto>(`${gw}/api/v1/sources/verify-local?role=${role}`, { method: "POST" });
export const postClassroomInject = (gw: string, role: SessionRoleName, body: { inject_code: string; target_side: string; rationale: string }) =>
  postJson<AssumptionLedgerEntryDto>(`${gw}/api/v1/adjudication/inject?role=${role}`, body);
export const fetchReplicationPackage = (gw: string, role: SessionRoleName, runId: string) =>
  reqJson<ReplicationPackageDto>(`${gw}/api/v1/runs/${encodeURIComponent(runId)}/replication-package?role=${role}`);
export const postReplicateRun = (gw: string, role: SessionRoleName, pkg: ReplicationPackageDto) =>
  postJson<ReplicationVerifyRespDto>(`${gw}/api/v1/runs/replicate?role=${role}`, pkg);
export const postCoherentAutoPlan = (gw: string, role: SessionRoleName, body: CoherentAutoPlanReqDto) =>
  postJson<CoherentAutoPlanRespDto>(`${gw}/api/v1/coalitions/auto-plan?role=${role}`, body);
