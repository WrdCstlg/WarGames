import { renderSidc2525eSvg } from "@polemos/symbology-msdl";
import { inspectPlwsFrame, resolveGatewayEndpoints, type PlwsFrameSummary } from "./plwsWire.js";

export const sidcDataUri = (sidc: string): string =>
  `data:image/svg+xml;utf8,${encodeURIComponent(renderSidc2525eSvg(sidc, "Operational"))}`;

export type { PlwsFrameSummary };
export type SessionRoleName = "BlueCommand" | "RedCommand" | "WhiteCellAdjudicator" | "GreenNeutral";
export type MapMode = "SELECT" | "MOVE" | "STRIKE" | "DEPLOY" | "MEASURE";
export type BasemapStyle =
  | "VECTOR"
  | "DARK"
  | "DARK_CLEAN"
  | "ESRI_SAT"
  | "EOX_S2"
  | "OPENTOPO"
  | "ESRI_TOPO"
  | "USGS_TOPO"
  | "ESRI_OCEAN"
  | "ESRI_STREET"
  | "ESRI_LIGHT"
  | "OSM";

export const DEFAULT_GATEWAY_URL = "http://127.0.0.1:18088";
export const SESSION_ROLES: readonly SessionRoleName[] = ["BlueCommand", "RedCommand", "WhiteCellAdjudicator", "GreenNeutral"];

export interface ConventionalWeaponDto {
  readonly sku: string;
  readonly name: string;
  readonly category: string;
  readonly max_range_m: number;
  readonly base_pk: number;
  readonly default_salvo: number;
  readonly warhead_class: string;
}

export interface ReserveUnitTemplateDto {
  readonly template_id: string;
  readonly faction_id: number;
  readonly branch: string;
  readonly callsign_prefix: string;
  readonly platform: string;
  readonly sidc_2525e: string;
  readonly domain: string;
  readonly hull_count: number;
  readonly munition_rounds: number;
  readonly primary_sku: string;
}

export interface StrategicBaseDto {
  readonly name: string;
  readonly kind: string;
  readonly faction_id: number;
  readonly lat_deg: number;
  readonly lon_deg: number;
}

export interface TheaterDescriptorDto {
  readonly id: string;
  readonly name: string;
  readonly subtitle: string;
  readonly macro_region?: string;
  readonly center_lat: number;
  readonly center_lon: number;
  readonly default_zoom: number;
  readonly bases: readonly StrategicBaseDto[];
}

export interface CopUnitDto {
  readonly entity_id: number;
  readonly faction_id: number;
  readonly callsign: string;
  readonly branch: string;
  readonly platform: string;
  readonly domain: string;
  readonly sidc_2525e: string;
  readonly lat_deg: number;
  readonly lon_deg: number;
  readonly alt_m: number;
  readonly hull_count: number;
  readonly initial_hulls: number;
  readonly munition_rounds: number;
  readonly fuel_kg: number;
  readonly readiness_pct: number;
  readonly suppression_pct: number;
  readonly max_speed_mps: number;
  readonly sensor_range_km: number;
  readonly primary_sku: string;
  readonly secondary_sku: string;
  readonly pending_waypoints: number;
  readonly tactical_task?: string;
}

/** Seconds of simulated time per campaign step (`coalition_engine.rs` uses the same 300 s step). */
export const STEP_SECONDS = 300;

export interface LiveBranchDto {
  readonly branch: string;
  readonly initial_hulls: number;
  readonly surviving_hulls: number;
  readonly lost_hulls: number;
}

/** One side of the observed playthrough (`D-035`). The gateway redacts the opposing side under fog of war. */
export interface LiveSideDto {
  readonly faction_id: number;
  readonly initial_hulls: number;
  readonly surviving_hulls: number;
  readonly lost_hulls: number;
  readonly loss_ratio: number;
  readonly mean_readiness_pct: number;
  readonly munition_remaining_ratio: number;
  readonly flot_progress_km: number;
  readonly active_doctrine: string;
  readonly campaign_phase: string;
  readonly nuclear_backed: boolean;
  readonly existential_threshold: number;
  readonly branches: readonly LiveBranchDto[];
}

export interface LiveOutcomeDto {
  readonly sim_elapsed_seconds: number;
  readonly side_a: LiveSideDto;
  readonly side_b: LiveSideDto;
  readonly escalation_shadow_index: number;
  readonly existential_standoff_triggered: boolean;
  readonly simulated_outcome_regime: string;
}

export interface CopTrackDto {
  readonly track_id: number;
  readonly observer_faction_id: number;
  readonly suspected_sidc_2525e: string;
  readonly confidence: number;
  readonly lat_deg: number;
  readonly lon_deg: number;
  readonly alt_m: number;
  readonly cep_m: number;
  readonly sensor_mask: number;
}

export interface BdaEventDto {
  readonly tick: number;
  readonly shooter_callsign: string;
  readonly target_callsign: string;
  readonly munition_sku: string;
  readonly range_km: number;
  readonly kills: number;
}

export interface SalvoVectorDto {
  readonly tick: number;
  readonly shooter_faction: number;
  readonly from_lat: number;
  readonly from_lon: number;
  readonly to_lat: number;
  readonly to_lon: number;
  readonly munition_sku: string;
  readonly kills: number;
}

export interface CopResponseData {
  readonly run_id: string;
  readonly tick_index: number;
  readonly role: SessionRoleName;
  readonly filter_mode: string;
  readonly state_sha256_hex: string;
  readonly theater: TheaterDescriptorDto;
  readonly own_units: readonly CopUnitDto[];
  readonly sensor_tracks: readonly CopTrackDto[];
  readonly truth_units?: readonly CopUnitDto[];
  readonly bda_feed: readonly BdaEventDto[];
  readonly recent_salvos: readonly SalvoVectorDto[];
  readonly own_losses: number;
  readonly confirmed_enemy_kills: number;
  readonly sim_elapsed_seconds?: number;
  readonly live_outcome?: LiveOutcomeDto;
}

export interface CatalogResponseData {
  readonly conventional_only: boolean;
  readonly wmd_allowed: boolean;
  readonly theaters: readonly TheaterDescriptorDto[];
  readonly global_theaters?: readonly TheaterDescriptorDto[];
  readonly weapons: readonly ConventionalWeaponDto[];
  readonly reserves: readonly ReserveUnitTemplateDto[];
}

export interface LandPoly {
  readonly name: string;
  readonly iso3?: string;
  readonly theater: string;
  readonly coords: ReadonlyArray<readonly [number, number]>;
}

export const roleFaction = (r: SessionRoleName): number =>
  r === "BlueCommand" ? 1 : r === "RedCommand" ? 2 : r === "GreenNeutral" ? 3 : 0;

export function geoDistKm(aLat: number, aLon: number, bLat: number, bLon: number): number {
  const k = Math.PI / 180;
  const h = Math.sin(((bLat - aLat) * k) / 2) ** 2 + Math.cos(aLat * k) * Math.cos(bLat * k) * Math.sin(((bLon - aLon) * k) / 2) ** 2;
  return 12742.0176 * Math.atan2(Math.sqrt(h), Math.sqrt(Math.max(0, 1 - h)));
}

async function api<T>(url: string, body?: unknown): Promise<T> {
  const res = await fetch(url, body !== undefined ? { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) } : undefined);
  const j = (await res.json()) as { code?: string; message?: string; data?: T };
  if (!res.ok || !j.data) throw new Error(`${res.status} ${j.code ?? "ERR"}: ${j.message ?? "Failed"}`);
  return j.data;
}

export const fetchGeoPolygons = (): Promise<readonly LandPoly[]> =>
  fetch("/wargame-geo.json").then((r) => r.json() as Promise<{ landPolygons?: LandPoly[] }>).then((j) => j.landPolygons ?? []).catch(() => []);

export const fetchCatalog = (b: string): Promise<CatalogResponseData> => api(`${b}/api/v1/theaters`);
export const fetchCop = (b: string, r: SessionRoleName): Promise<CopResponseData> => api(`${b}/api/v1/cop?role=${r}`);
export const postScenario = (b: string, r: SessionRoleName, tid: string): Promise<unknown> => api(`${b}/api/v1/scenario?role=${r}`, { theater_id: tid });
export const postStep = (b: string, r: SessionRoleName, dt: number, steps: number, ai: boolean, autoAdaptive = false): Promise<unknown> =>
  api(`${b}/api/v1/step?role=${r}`, { dt_s: dt, steps, ai_opponent: ai, auto_adaptive: autoAdaptive });
export const postDeploy = (b: string, r: SessionRoleName, tpl: string, lat: number, lon: number): Promise<unknown> =>
  api(`${b}/api/v1/deploy?role=${r}`, { template_id: tpl, lat_deg: lat, lon_deg: lon });
export const postOrder = (b: string, r: SessionRoleName, ord: unknown): Promise<unknown> => api(`${b}/api/v1/orders?role=${r}`, ord);

export function openPlwsWireProbe(base: string, runId: string, role: SessionRoleName, onFrame: (f: PlwsFrameSummary | null) => void): () => void {
  const ep = resolveGatewayEndpoints(base, runId, role);
  if (!ep) return () => {};
  let dead = false;
  const ws = new WebSocket(ep.ws);
  ws.binaryType = "arraybuffer";
  ws.onmessage = (ev: MessageEvent) => {
    if (!dead && ev.data instanceof ArrayBuffer) onFrame(inspectPlwsFrame(ev.data, role === "WhiteCellAdjudicator", roleFaction(role)));
  };
  return () => {
    dead = true;
    if (ws.readyState < 2) ws.close();
  };
}
