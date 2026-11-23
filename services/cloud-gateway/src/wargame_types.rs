//! Shared DTOs and runtime metadata structures for the Joint Multi-Domain Wargame (`D-014`).

use crate::{
    theater_catalog::{build_legacy_seed_meta, TheaterDescriptorDto, UnitDoctrineMeta},
    weapons_catalog::{ConventionalWeaponDto, ReserveUnitTemplateDto},
    SessionRole,
};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BdaEventDto {
    pub tick: u64,
    pub shooter_id: u64,
    pub shooter_faction: u16,
    pub shooter_callsign: String,
    pub target_id: u64,
    pub target_faction: u16,
    pub target_callsign: String,
    pub munition_sku: String,
    pub range_km: f64,
    pub hit_prob: f32,
    pub kills: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SalvoVectorDto {
    pub tick: u64,
    pub shooter_id: u64,
    pub shooter_faction: u16,
    pub from_lat: f64,
    pub from_lon: f64,
    pub to_lat: f64,
    pub to_lon: f64,
    pub munition_sku: String,
    pub kills: u32,
}

#[derive(Debug, Clone)]
pub struct TheaterRuntimeState {
    pub descriptor: TheaterDescriptorDto,
    pub dynamic_sensors_enabled: bool,
    pub next_dynamic_id: u64,
    pub ai_seq: u64,
    pub unit_meta: IndexMap<u64, UnitDoctrineMeta>,
    pub bda_log: VecDeque<BdaEventDto>,
    pub recent_salvos: VecDeque<SalvoVectorDto>,
    pub posture: polemos_schemas::TheaterEngagementPosture,
    pub side_a_is_defending: bool,
    pub side_b_is_defending: bool,
    pub side_a_nuclear_backed: bool,
    pub side_b_nuclear_backed: bool,
    pub side_a_existential_threshold: f64,
    pub side_b_existential_threshold: f64,
    pub side_a_breakpoint: f64,
    pub side_b_breakpoint: f64,
    pub initial_dist_to_obj_km_a: Option<f64>,
    pub initial_dist_to_obj_km_b: Option<f64>,
    pub side_a_doctrine: String,
    pub side_b_doctrine: String,
    pub side_a_phase: String,
    pub side_b_phase: String,
    pub last_step_dt_s: f64,
    pub unit_tactical_tasks: BTreeMap<u64, String>,
    pub confirmed_kills_by_pair: BTreeMap<(u16, u16), u32>,
}

impl Default for TheaterRuntimeState {
    fn default() -> Self {
        let (descriptor, unit_meta) = build_legacy_seed_meta();
        let mut s = Self::from_joint(descriptor, unit_meta);
        s.dynamic_sensors_enabled = false;
        s
    }
}

impl TheaterRuntimeState {
    pub fn from_joint(
        descriptor: TheaterDescriptorDto,
        unit_meta: IndexMap<u64, UnitDoctrineMeta>,
    ) -> Self {
        Self {
            descriptor,
            dynamic_sensors_enabled: true,
            next_dynamic_id: 10_000,
            ai_seq: 1,
            unit_meta,
            bda_log: VecDeque::new(),
            recent_salvos: VecDeque::new(),
            posture: polemos_schemas::TheaterEngagementPosture::CoreSecurityCompetition,
            side_a_is_defending: false,
            side_b_is_defending: false,
            side_a_nuclear_backed: false,
            side_b_nuclear_backed: false,
            side_a_existential_threshold: 0.45,
            side_b_existential_threshold: 0.45,
            side_a_breakpoint: 0.38,
            side_b_breakpoint: 0.38,
            initial_dist_to_obj_km_a: None,
            initial_dist_to_obj_km_b: None,
            side_a_doctrine: "JointMultiDomainShaping".to_string(),
            side_b_doctrine: "JointMultiDomainShaping".to_string(),
            side_a_phase: "IsrAndSeadShaping".to_string(),
            side_b_phase: "IsrAndSeadShaping".to_string(),
            last_step_dt_s: 30.0,
            unit_tactical_tasks: BTreeMap::new(),
            confirmed_kills_by_pair: BTreeMap::new(),
        }
    }

    /// Monotonic cumulative kills inflicted by `shooter_faction` on `target_faction` (`OBS-17-3`).
    pub fn cumulative_kills(&self, shooter_faction: u16, target_faction: u16) -> u32 {
        self.confirmed_kills_by_pair
            .get(&(shooter_faction, target_faction))
            .copied()
            .unwrap_or(0)
    }

    /// Monotonic cumulative kills across all targets for `shooter_faction` (or all factions if `None`).
    pub fn total_confirmed_kills_for(&self, shooter_faction: Option<u16>) -> u32 {
        self.confirmed_kills_by_pair
            .iter()
            .filter(|((sh, _), _)| shooter_faction.is_none_or(|f| *sh == f))
            .map(|(_, &k)| k)
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogResponseData {
    pub conventional_only: bool,
    pub wmd_allowed: bool,
    pub theaters: Vec<TheaterDescriptorDto>,
    #[serde(default)]
    pub global_theaters: Vec<TheaterDescriptorDto>,
    pub weapons: Vec<ConventionalWeaponDto>,
    pub reserves: Vec<ReserveUnitTemplateDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopUnitDto {
    pub entity_id: u64,
    pub faction_id: u16,
    pub callsign: String,
    pub branch: String,
    pub platform: String,
    pub domain: String,
    pub sidc_2525e: String,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
    pub hull_count: u32,
    pub initial_hulls: u32,
    pub munition_rounds: u32,
    pub fuel_kg: f32,
    pub readiness_pct: f32,
    pub suppression_pct: f32,
    pub max_speed_mps: f32,
    pub sensor_range_km: f64,
    pub primary_sku: String,
    pub secondary_sku: String,
    pub pending_waypoints: usize,
    #[serde(default)]
    pub tactical_task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipment_class: Option<String>,
    #[serde(default)]
    pub cooldown_remaining_s: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopTrackDto {
    pub track_id: u64,
    pub observer_faction_id: u16,
    pub suspected_sidc_2525e: String,
    pub confidence: f32,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub alt_m: f64,
    pub cep_m: f32,
    pub sensor_mask: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CopResponseData {
    pub run_id: String,
    pub tick_index: u64,
    pub role: SessionRole,
    pub filter_mode: String,
    pub state_sha256_hex: String,
    pub theater: TheaterDescriptorDto,
    pub own_units: Vec<CopUnitDto>,
    pub sensor_tracks: Vec<CopTrackDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truth_units: Option<Vec<CopUnitDto>>,
    pub bda_feed: Vec<BdaEventDto>,
    pub recent_salvos: Vec<SalvoVectorDto>,
    pub own_losses: u32,
    pub confirmed_enemy_kills: u32,
    #[serde(default)]
    pub sim_elapsed_seconds: f64,
    #[serde(default)]
    pub last_step_dt_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_outcome: Option<crate::live_outcome::LiveOutcomeSummaryDto>,
}

#[derive(Debug, Deserialize)]
pub struct ScenarioSwitchReq {
    pub theater_id: String,
}

#[derive(Debug, Deserialize)]
pub struct StepSimReq {
    #[serde(default = "default_dt")]
    pub dt_s: f64,
    #[serde(default = "default_steps")]
    pub steps: u32,
    #[serde(default)]
    pub ai_opponent: bool,
    #[serde(default)]
    pub auto_adaptive: bool,
}
fn default_dt() -> f64 {
    30.0
}
fn default_steps() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
pub struct DeployReserveReq {
    pub template_id: String,
    pub lat_deg: f64,
    pub lon_deg: f64,
}

pub fn map_unit_dto(u: &sim_core::UnitEcsComponent, meta: &TheaterRuntimeState) -> CopUnitDto {
    let m = meta.unit_meta.get(&u.entity_id());
    let def_sku = || "SKU-120MM-APFSDS".to_string();
    CopUnitDto {
        entity_id: u.entity_id(),
        faction_id: u.faction_id(),
        callsign: m.map_or_else(|| format!("UNIT-{}", u.entity_id()), |x| x.callsign.clone()),
        branch: m.map_or_else(|| "Infantry".to_string(), |x| x.branch.clone()),
        platform: m.map_or_else(|| "Combat Unit".to_string(), |x| x.platform.clone()),
        domain: m.map_or_else(|| "Land".to_string(), |x| x.domain.clone()),
        sidc_2525e: u.sidc_2525e().to_string(),
        lat_deg: u.position().lat_deg,
        lon_deg: u.position().lon_deg,
        alt_m: u.position().alt_m,
        hull_count: u.hull_count(),
        initial_hulls: m.map_or(u.initial_hulls(), |x| x.initial_hulls),
        munition_rounds: u.munition_rounds(),
        fuel_kg: u.fuel_kg(),
        readiness_pct: u.readiness_pct(),
        suppression_pct: u.suppression_pct(),
        max_speed_mps: m.map_or(15.0, |x| x.max_speed_mps),
        sensor_range_km: m.map_or(45.0, |x| x.sensor_range_km),
        primary_sku: m.map_or_else(def_sku, |x| x.primary_sku.clone()),
        secondary_sku: m.map_or_else(def_sku, |x| x.secondary_sku.clone()),
        pending_waypoints: u.pending_waypoint_count(),
        tactical_task: meta
            .unit_tactical_tasks
            .get(&u.entity_id())
            .cloned()
            .unwrap_or_else(|| u.tactical_task().to_string()),
        equipment_class: u.equipment_class().map(|c| c.class_code().to_string()),
        cooldown_remaining_s: u.weapon_cooldown_remaining_s(),
    }
}
