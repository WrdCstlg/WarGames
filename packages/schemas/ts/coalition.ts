export type SourceConfidenceName = "Low" | "Likely" | "High";
export type DataSourceTierName =
  | "MODEL_PRIOR"
  | "BUNDLED"
  | "ANALYST_AUTHORED"
  | "LOCAL_IMPORT"
  | "INSTITUTION_IMPORT";

export interface SourcedValueDto {
  readonly value: number;
  readonly low: number;
  readonly high: number;
  readonly source_id: string;
  readonly locator: string;
  readonly retrieved_on: string;
  readonly confidence: SourceConfidenceName;
  readonly tier: DataSourceTierName;
  readonly as_of_year?: number;
  readonly notes?: string;
}

export type ServiceBranchKindName =
  | "GroundForces"
  | "AirForce"
  | "NavalForces"
  | "JointEnablers";

export type TheaterEngagementPostureName =
  | "CoreSecurityCompetition"
  | "PeripheryExpeditionary";

export type AggregateEquipmentClassName =
  | "MainBattleTank"
  | "InfantryFightingVehicleApc"
  | "MotorizedLightInfantry"
  | "SelfPropelledArtillery"
  | "MultipleLaunchRocketSystem"
  | "ShortMediumRangeSam"
  | "LongRangeSam"
  | "ConventionalTheaterMissileEw"
  | "MultiroleFighter"
  | "StrikeBomberConventional"
  | "AttackHelicopter"
  | "ArmedUcavDroneWing"
  | "AewAndIsrAircraft"
  | "TankerTransportAircraft"
  | "AircraftCarrier"
  | "CruiserDestroyer"
  | "FrigateCorvette"
  | "AmphibiousSealiftShip"
  | "AttackSubmarineDiesel"
  | "AttackSubmarineNuclearPowered";

export type DeterrencePostureKindName =
  | "IndependentDeterrent"
  | "ExtendedUmbrella"
  | "ConventionalOnly";

export interface DeterrencePostureDto {
  readonly posture: DeterrencePostureKindName;
  readonly umbrella_guarantor_iso3?: string | null;
  readonly existential_threat_threshold: SourcedValueDto;
  readonly doctrine_note: string;
  readonly source_id: string;
  readonly locator: string;
  readonly retrieved_on: string;
}

export interface CountryProfileDto {
  readonly iso3: string;
  readonly name: string;
  readonly region: string;
  readonly cow_ccode?: number | null;
  readonly gw_code?: number | null;
  readonly capital_lat_deg: number;
  readonly capital_lon_deg: number;
  readonly as_of_year: number;
  readonly is_stale_snapshot?: boolean;
  readonly national_resources: {
    readonly population: SourcedValueDto;
    readonly gdp_usd: SourcedValueDto;
    readonly urban_population?: SourcedValueDto;
    readonly iron_steel_tons?: SourcedValueDto;
    readonly primary_energy_pec?: SourcedValueDto;
  };
  readonly national_performance: {
    readonly mobilization_capacity: SourcedValueDto;
    readonly c2_readiness_index: SourcedValueDto;
  };
  readonly military_capability: {
    readonly active_personnel: SourcedValueDto;
    readonly reserve_personnel?: SourcedValueDto;
    readonly military_expenditure_usd?: SourcedValueDto;
    readonly military_expenditure_pct_gdp: SourcedValueDto;
    readonly cinc_score?: SourcedValueDto;
  };
  readonly service_branches: readonly string[];
  readonly deterrence_posture: DeterrencePostureDto;
  readonly competing_estimates?: readonly {
    readonly field_key: string;
    readonly estimate: SourcedValueDto;
  }[];
}

export interface ForceInventoryEntryDto {
  readonly equipment_class: AggregateEquipmentClassName;
  readonly platform_label: string;
  readonly inventory_count: SourcedValueDto;
  readonly readiness_rate: SourcedValueDto;
}

export interface ForceInventoryDto {
  readonly iso3: string;
  readonly as_of_year: number;
  readonly entries: readonly ForceInventoryEntryDto[];
}

export type SessionPurposeKindName =
  | "SystemExploration"
  | "Innovation"
  | "AlternativeConditions"
  | "Evaluation";

export interface FrontClassCommitmentDto {
  readonly iso3: string;
  readonly front_id: string;
  readonly equipment_class: AggregateEquipmentClassName;
  readonly committed_share: number;
}

export interface CoalitionSideSpecDto {
  readonly side_id: string;
  readonly name: string;
  readonly faction_id: number;
  readonly lead_nation: string;
  readonly members: readonly string[];
  readonly commitments: readonly FrontClassCommitmentDto[];
  readonly interoperability_factor: SourcedValueDto;
  readonly will_to_fight_breakpoint: SourcedValueDto;
}

export interface DatasetManifestEntryDto {
  readonly dataset_id: string;
  readonly source_name: string;
  readonly source_version: string;
  readonly source_uri: string;
  readonly license_tier: string;
  readonly commercial_build_allowed: boolean;
  readonly redistribution_allowed: boolean;
  readonly storage_scope: "BUNDLED" | "LOCAL_ONLY";
  readonly sha256_hex: string;
  readonly attribution_notice: string;
  readonly download_instructions?: string;
}

export interface CoalitionScenarioDto {
  readonly scenario_id: string;
  readonly name: string;
  readonly security_classification: "UNCLASSIFIED";
  readonly session_purpose: SessionPurposeKindName;
  readonly theater_ref: string;
  readonly start_date: string;
  readonly as_of_year: number;
  readonly is_backcast?: boolean;
  readonly historical_comparison_note?: string;
  readonly master_seed: number;
  readonly sides: readonly CoalitionSideSpecDto[];
  readonly neutrals: readonly string[];
  readonly data_manifest: {
    readonly manifest_version: string;
    readonly generated_at: string;
    readonly selection_rule: "TierPrecedenceMostRecent" | "EnvelopeSpanningAllSources";
    readonly datasets: readonly DatasetManifestEntryDto[];
  };
}
