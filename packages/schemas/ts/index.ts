export * as Wire from "./generated/polemos/wire.js";
export * from "./coalition.js";

export interface GeoCoordWgs84Dto {
  readonly lat_deg: number;
  readonly lon_deg: number;
  readonly alt_m: number;
}

export type ScaleTierName = "Tactical" | "Operational" | "Strategic";
export type DomainName = "Land" | "Air" | "MaritimeSurface" | "Subsurface" | "Space" | "Cyber";
export type C2ChannelName = "Fiber" | "Satcom" | "VhfTactical" | "HfBeyondLos" | "AcousticSub";
export type PerceptualFilterModeName = "WhiteCellGroundTruth" | "FactionSensorFiltered";

export interface CbmlMoveOrderDto {
  readonly kind: "MoveOrder";
  readonly waypoints: readonly GeoCoordWgs84Dto[];
  readonly speed_limit_mps: number;
  readonly domain: DomainName;
}

export interface CbmlEngageOrderDto {
  readonly kind: "EngageOrder";
  readonly target_track_or_node_id: number;
  readonly munition_sku_id: string;
  readonly salvo_count: number;
  readonly max_range_m: number;
}

export type CbmlOrderPayloadDto = CbmlMoveOrderDto | CbmlEngageOrderDto;

export interface CbmlOrderEnvelopeDto {
  readonly order_id: string;
  readonly issuer_id: string;
  readonly faction_id: number;
  readonly target_unit_ids: readonly number[];
  readonly issued_tick: number;
  readonly c2_channel: C2ChannelName;
  readonly payload_type: CbmlOrderPayloadDto["kind"];
  readonly payload: CbmlOrderPayloadDto;
}
