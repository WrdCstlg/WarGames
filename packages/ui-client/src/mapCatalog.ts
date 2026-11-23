import type { BasemapStyle } from "./wargameClient.js";

export type BasemapFamily = "OFFLINE" | "C4ISR" | "IMAGERY" | "TOPO" | "NAVAL" | "DAYLIGHT";

export interface BasemapDescriptor {
  readonly id: BasemapStyle; readonly shortLabel: string; readonly fullLabel: string;
  readonly family: BasemapFamily; readonly maxNativeZoom: number; readonly bgHex: string;
  readonly tileClass: string; readonly defaultLabelsOn: boolean; readonly attribution: string;
}

export const ARCGIS = "https://services.arcgisonline.com/ArcGIS/rest/services";
const SRV = "https://server.arcgisonline.com/ArcGIS/rest/services";
const EHG = "Esri, HERE, Garmin, OpenStreetMap";
const RAW_BM: readonly (readonly [BasemapStyle, string, BasemapFamily, number, string, string, boolean, string])[] = [
  ["VECTOR", "Offline Atlas", "OFFLINE", 16, "#06111c", "wg-tile", false, "Natural Earth 1:110m (Public Domain CC0)"],
  ["DARK", "Dark Gray", "C4ISR", 16, "#0a1118", "wg-tile", true, EHG],
  ["DARK_CLEAN", "Dark Clean", "C4ISR", 16, "#091017", "wg-tile", false, EHG],
  ["ESRI_SAT", "Satellite", "IMAGERY", 17, "#050d16", "wg-tile wg-tile-sat", true, "Esri, Maxar, Earthstar Geographics"],
  ["EOX_S2", "Sentinel-2", "IMAGERY", 14, "#050d16", "wg-tile wg-tile-sat", true, "EOX / Copernicus Sentinel CC-BY 4.0"],
  ["OPENTOPO", "Mil Topo", "TOPO", 16, "#0a141e", "wg-tile wg-tile-topo-tac", false, "OpenTopoMap (CC-BY-SA) / SRTM"],
  ["ESRI_TOPO", "Shaded Topo", "TOPO", 17, "#0d1721", "wg-tile wg-tile-day", false, "Esri, USGS, NOAA, Garmin"],
  ["USGS_TOPO", "USGS Topo", "TOPO", 16, "#0d1721", "wg-tile wg-tile-day", false, "USGS The National Map (Public Domain)"],
  ["ESRI_OCEAN", "Bathymetry", "NAVAL", 13, "#071829", "wg-tile wg-tile-ocean", true, "Esri, GEBCO, NOAA, NatGeo"],
  ["ESRI_STREET", "Ops Street", "DAYLIGHT", 17, "#0e1b26", "wg-tile wg-tile-day", false, "Esri, HERE, Garmin, USGS"],
  ["ESRI_LIGHT", "Light Gray", "DAYLIGHT", 16, "#13202d", "wg-tile wg-tile-day", true, EHG],
  ["OSM", "OSM Infra", "DAYLIGHT", 18, "#0b1520", "wg-tile wg-tile-day", false, "OpenStreetMap contributors (ODbL)"],
];

export const BASEMAP_CATALOG: readonly BasemapDescriptor[] = RAW_BM.map(
  ([id, shortLabel, family, maxNativeZoom, bgHex, tileClass, defaultLabelsOn, attribution]) => ({
    id, shortLabel, fullLabel: `${shortLabel} (${attribution})`, family, maxNativeZoom, bgHex, tileClass, defaultLabelsOn, attribution,
  }),
);

export const QUICK_BASEMAP_IDS: readonly BasemapStyle[] = ["VECTOR", "DARK", "ESRI_SAT", "OPENTOPO", "ESRI_OCEAN", "ESRI_LIGHT"];

export interface MapOverlayToggles {
  readonly hybridLabels: boolean; readonly hillshade: boolean; readonly nauticalSeamarks: boolean;
  readonly sovereigntyBorders: boolean; readonly logisticsArcs: boolean; readonly chokepoints: boolean;
  readonly graticuleGrid: boolean; readonly miniMap: boolean;
}

export const DEFAULT_MAP_OVERLAYS: MapOverlayToggles = {
  hybridLabels: false, hillshade: false, nauticalSeamarks: false, sovereigntyBorders: true,
  logisticsArcs: false, chokepoints: true, graticuleGrid: true, miniMap: true,
};

export interface MapCapitalPin { readonly iso3: string; readonly name: string; readonly lat: number; readonly lon: number; }
export interface MapCoalitionContext {
  readonly sideA: readonly string[]; readonly sideB: readonly string[]; readonly neutrals: readonly string[];
  readonly capitals: readonly MapCapitalPin[]; readonly lsgByIso3: Readonly<Record<string, number>>; readonly isPeriphery: boolean;
}
export interface StrategicChokepoint { readonly id: string; readonly name: string; readonly kind: "NAVAL" | "LAND"; readonly lat: number; readonly lon: number; }

const RAW_CP: readonly (readonly [string, string, "NAVAL" | "LAND", number, number])[] = [
  ["suwalki", "Suwalki Gap", "LAND", 54.25, 23.15], ["giuk", "GIUK Gap", "NAVAL", 63.2, -14.5],
  ["danish", "Danish Straits", "NAVAL", 55.65, 11.0], ["turkish", "Turkish Straits", "NAVAL", 41.08, 29.05],
  ["suez", "Suez Canal", "NAVAL", 30.58, 32.34], ["bab", "Bab el-Mandeb", "NAVAL", 12.58, 43.33],
  ["hormuz", "Strait of Hormuz", "NAVAL", 26.56, 56.25], ["malacca", "Strait of Malacca", "NAVAL", 2.5, 101.4],
  ["taiwan_st", "Taiwan Strait", "NAVAL", 24.45, 119.55], ["bashi", "Bashi / Luzon Ch.", "NAVAL", 20.2, 121.6],
  ["miyako", "Miyako Strait", "NAVAL", 25.3, 126.1], ["tsushima", "Korea / Tsushima St.", "NAVAL", 34.35, 129.3],
  ["panama", "Panama Canal", "NAVAL", 9.08, -79.68], ["good_hope", "Cape of Good Hope", "NAVAL", -34.36, 18.47],
];
export const STRATEGIC_CHOKEPOINTS: readonly StrategicChokepoint[] = RAW_CP.map(([id, name, kind, lat, lon]) => ({ id, name, kind, lat, lon }));

export interface TileSpec { readonly key: string; readonly url: string; readonly left: number; readonly top: number; readonly size: number; }
export const getBasemapMeta = (id: BasemapStyle): BasemapDescriptor => BASEMAP_CATALOG.find((b) => b.id === id) ?? BASEMAP_CATALOG[0]!;

export function buildBasemapTileUrl(id: BasemapStyle, z: number, x: number, y: number): string {
  const sb = ["a", "b", "c"][(x + y) % 3] ?? "a";
  const t = `MapServer/tile/${z}/${y}/${x}`;
  switch (id) {
    case "VECTOR": return "";
    case "DARK": case "DARK_CLEAN": return `${ARCGIS}/Canvas/World_Dark_Gray_Base/${t}`;
    case "ESRI_SAT": return `${SRV}/World_Imagery/${t}`;
    case "EOX_S2": return `https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2020_3857/default/g/${z}/${y}/${x}.jpg`;
    case "OPENTOPO": return `https://${sb}.tile.opentopomap.org/${z}/${x}/${y}.png`;
    case "ESRI_TOPO": return `${SRV}/World_Topo_Map/${t}`;
    case "USGS_TOPO": return `https://basemap.nationalmap.gov/arcgis/rest/services/USGSTopo/${t}`;
    case "ESRI_OCEAN": return `${SRV}/Ocean/World_Ocean_Base/${t}`;
    case "ESRI_STREET": return `${SRV}/World_Street_Map/${t}`;
    case "ESRI_LIGHT": return `${ARCGIS}/Canvas/World_Light_Gray_Base/${t}`;
    case "OSM": return `https://tile.openstreetmap.org/${z}/${x}/${y}.png`;
  }
}

export function buildLabelOverlayUrl(basemap: BasemapStyle, z: number, x: number, y: number): string {
  const t = `MapServer/tile/${z}/${y}/${x}`;
  if (basemap === "DARK" || basemap === "DARK_CLEAN" || basemap === "VECTOR") return `${ARCGIS}/Canvas/World_Dark_Gray_Reference/${t}`;
  if (basemap === "ESRI_LIGHT") return `${ARCGIS}/Canvas/World_Light_Gray_Reference/${t}`;
  return `${ARCGIS}/Reference/World_Boundaries_and_Places/${t}`;
}

export function computeTileGrid(
  cx: number, cy: number, w: number, h: number, zoom: number, maxNativeZoom: number,
  prefix: string, urlFn: (tz: number, wx: number, ty: number) => string,
): TileSpec[] {
  const tz = Math.min(zoom, maxNativeZoom);
  const tilePx = 256 * 2 ** (zoom - tz);
  const m = 2 ** tz;
  const out: TileSpec[] = [];
  for (let tx = Math.floor((cx - w / 2) / tilePx); tx <= Math.floor((cx + w / 2) / tilePx); tx++) {
    for (let ty = Math.max(0, Math.floor((cy - h / 2) / tilePx)); ty <= Math.min(m - 1, Math.floor((cy + h / 2) / tilePx)); ty++) {
      const url = urlFn(tz, ((tx % m) + m) % m, ty);
      if (url) out.push({ key: `${prefix}-${tz}-${tx}-${ty}`, url, left: tx * tilePx - cx + w / 2, top: ty * tilePx - cy + h / 2, size: tilePx });
    }
  }
  return out;
}

export function greatCircleSegments(lat1: number, lon1: number, lat2: number, lon2: number, steps = 28): ReadonlyArray<ReadonlyArray<readonly [number, number]>> {
  const r = Math.PI / 180;
  const p1 = lat1 * r, l1 = lon1 * r, p2 = lat2 * r, l2 = lon2 * r;
  const v1 = [Math.cos(p1) * Math.cos(l1), Math.cos(p1) * Math.sin(l1), Math.sin(p1)];
  const v2 = [Math.cos(p2) * Math.cos(l2), Math.cos(p2) * Math.sin(l2), Math.sin(p2)];
  const om = Math.acos(Math.max(-1, Math.min(1, v1[0]! * v2[0]! + v1[1]! * v2[1]! + v1[2]! * v2[2]!)));
  const sinOm = Math.sin(om);
  const segs: Array<Array<readonly [number, number]>> = [[]];
  for (let i = 0; i <= steps; i++) {
    const f = i / steps;
    const a = sinOm < 1e-6 ? 1 - f : Math.sin((1 - f) * om) / sinOm;
    const b = sinOm < 1e-6 ? f : Math.sin(f * om) / sinOm;
    const x = a * v1[0]! + b * v2[0]!, y = a * v1[1]! + b * v2[1]!, z = a * v1[2]! + b * v2[2]!;
    const pt: readonly [number, number] = [(Math.atan2(z, Math.hypot(x, y)) * 180) / Math.PI, (Math.atan2(y, x) * 180) / Math.PI];
    const cur = segs[segs.length - 1]!;
    if (cur.length > 0 && Math.abs(pt[1] - cur[cur.length - 1]![1]) > 170) segs.push([pt]); else cur.push(pt);
  }
  return segs.filter((s) => s.length >= 2);
}

export function initialBearingDeg(lat1: number, lon1: number, lat2: number, lon2: number): number {
  const r = Math.PI / 180;
  const dLon = (lon2 - lon1) * r;
  return (((Math.atan2(Math.sin(dLon) * Math.cos(lat2 * r), Math.cos(lat1 * r) * Math.sin(lat2 * r) - Math.sin(lat1 * r) * Math.cos(lat2 * r) * Math.cos(dLon)) * 180) / Math.PI) + 360) % 360;
}

export function scaleBarMetrics(lat: number, zoom: number): { kmLabel: string; kmPx: number; nmLabel: string; nmPx: number } {
  const mPerPx = Math.max(0.5, (Math.cos((Math.max(-80, Math.min(80, lat)) * Math.PI) / 180) * 40075016.686) / (256 * 2 ** zoom));
  const km = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000].find((s) => s * 1000 >= mPerPx * 48.4) ?? 5000;
  const nm = Math.max(1, Math.round(km / 1.852 >= 10 ? Math.round(km / 1.852 / 5) * 5 : km / 1.852));
  return { kmLabel: `${km} km`, kmPx: Math.round((km * 1000) / mPerPx), nmLabel: `${nm} nm`, nmPx: Math.round((nm * 1852) / mPerPx) };
}
