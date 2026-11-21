export interface BranchLossQuantilesDto {
  readonly branch: string;
  readonly initial_hulls: number;
  readonly loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly lost_hulls_p10_p50_p90: readonly [number, number, number];
}

export interface CountryLossQuantilesDto {
  readonly iso3: string;
  readonly side_index: number;
  readonly initial_hulls: number;
  readonly loss_ratio_p10_p50_p90: readonly [number, number, number];
  readonly lost_hulls_p10_p50_p90: readonly [number, number, number];
}

export interface CampaignTimelinePointDto {
  readonly elapsed_hours: number;
  readonly phase_label: string;
  readonly side_a_loss_p10_p50_p90: readonly [number, number, number];
  readonly side_b_loss_p10_p50_p90: readonly [number, number, number];
  readonly flot_km_p10_p50_p90: readonly [number, number, number];
  readonly escalation_shadow_p50: number;
  readonly side_a_pgm_remaining_p50: number;
  readonly side_b_pgm_remaining_p50: number;
}

export interface CulminationSummaryDto {
  readonly horizon_hours: number;
  readonly side_a_culmination_probability: number;
  readonly side_b_culmination_probability: number;
  readonly side_a_pgm_exhaustion_hour_p50?: number;
  readonly side_b_pgm_exhaustion_hour_p50?: number;
  readonly mean_flot_km: number;
  readonly flot_km_p10_p50_p90: readonly [number, number, number];
}

export interface CoaCompareRespDto {
  readonly baseline_run_id: string;
  readonly candidate_run_id: string;
  readonly baseline_name: string;
  readonly candidate_name: string;
  readonly regime_probability_deltas: Readonly<Record<string, number>>;
  readonly conventional_probability_deltas: Readonly<Record<string, number>>;
  readonly side_a_p50_loss_delta: number;
  readonly side_b_p50_loss_delta: number;
  readonly escalation_shadow_p90_delta: number;
  readonly flot_p50_km_delta: number;
  readonly rdm_best_strategy_baseline: string;
  readonly rdm_best_strategy_candidate: string;
  readonly summary_prose: string;
}

export const STEP_DT_PRESETS: readonly (readonly [number, string])[] = [
  [30, "30s"], [300, "5m"], [1800, "30m"], [0, "Auto"],
];

export const HORIZON_HOUR_PRESETS: readonly (readonly [number, string])[] = [
  [2, "H+2h"], [12, "H+12h"], [72, "D+3"], [168, "D+7"], [336, "D+14"], [720, "D+30"],
];

export interface CoherentAutoPlanReqDto {
  readonly as_of_year: number; readonly focus_iso3: string;
  readonly auto_belligerents: boolean; readonly complete_allies?: boolean;
  readonly current_side_a: readonly string[];
  readonly current_side_b: readonly string[]; readonly current_neutrals: readonly string[];
  readonly auto_theater: boolean; readonly current_theater_ref: string;
  readonly auto_force_branches: readonly string[]; readonly auto_run_params: boolean;
}

export interface CoherentAutoPlanRespDto {
  readonly as_of_year: number; readonly focus_iso3: string;
  readonly side_a_iso3: readonly string[]; readonly side_b_iso3: readonly string[]; readonly neutrals_iso3: readonly string[];
  readonly theater_ref: string; readonly resolved_posture: import("./coalitionApi.js").ResolvedTheaterPostureRespDto;
  readonly theater_domain_archetype: string;
  readonly side_a_class_shares: Readonly<Record<import("@polemos/schemas").AggregateEquipmentClassName, number>>;
  readonly side_b_class_shares: Readonly<Record<import("@polemos/schemas").AggregateEquipmentClassName, number>>;
  readonly side_a_branch_shares: Readonly<Record<import("@polemos/schemas").ServiceBranchKindName, number>>;
  readonly side_b_branch_shares: Readonly<Record<import("@polemos/schemas").ServiceBranchKindName, number>>;
  readonly enable_extended_umbrella: boolean; readonly campaign_horizon_ticks: number;
  readonly mc_runs: number; readonly master_seed: number; readonly session_purpose: import("@polemos/schemas").SessionPurposeKindName;
  readonly rationale_bullets: readonly string[];
}
