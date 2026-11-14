import type { BasemapStyle } from "./wargameClient.js";

export type BasemapFamily = "OFFLINE" | "C4ISR" | "IMAGERY" | "TOPO" | "NAVAL" | "DAYLIGHT";

export interface BasemapDescriptor {
  readonly id: BasemapStyle;
  readonly shortLabel: string;
  readonly fullLabel: string;
  readonly family: BasemapFamily;
  readonly maxNativeZoom: number;
  readonly bgHex: string;
  readonly tileClass: string;
  readonly defaultLabelsOn: boolean;
  readonly attribution: string;
}

export const BASEMAP_CATALOG: readonly BasemapDescriptor[] = [
  { id: "VECTOR", shortLabel: "Offline Atlas", fullLabel: "Offline Global Sovereign Atlas (Natural Earth CC0)", family: "OFFLINE", maxNativeZoom: 16, bgHex: "#06111c", tileClass: "wg-tile", defaultLabelsOn: false, attribution: "Natural Earth 1:110m (Public Domain CC0)" },
  { id: "DARK", shortLabel: "Dark Gray", fullLabel: "C4ISR Dark Gray Canvas + Borders", family: "C4ISR", maxNativeZoom: 16, bgHex: "#0a1118", tileClass: "wg-tile", defaultLabelsOn: true, attribution: "Esri, HERE, Garmin, OpenStreetMap" },
  { id: "DARK_CLEAN", shortLabel: "Dark Clean", fullLabel: "C4ISR Dark Gray Base (No Labels)", family: "C4ISR", maxNativeZoom: 16, bgHex: "#091017", tileClass: "wg-tile", defaultLabelsOn: false, attribution: "Esri, HERE, Garmin, OpenStreetMap" },
  { id: "ESRI_SAT", shortLabel: "Satellite", fullLabel: "Satellite Reconnaissance (World Imagery)", family: "IMAGERY", maxNativeZoom: 17, bgHex: "#050d16", tileClass: "wg-tile wg-tile-sat", defaultLabelsOn: true, attribution: "Esri, Maxar, Earthstar Geographics" },
  { id: "EOX_S2", shortLabel: "Sentinel-2", fullLabel: "ESA Copernicus Sentinel-2 Cloudless (10m)", family: "IMAGERY", maxNativeZoom: 14, bgHex: "#050d16", tileClass: "wg-tile wg-tile-sat", defaultLabelsOn: true, attribution: "EOX / Copernicus Sentinel CC-BY 4.0" },
  { id: "OPENTOPO", shortLabel: "Mil Topo", fullLabel: "Military Topographic Contours (SRTM DEM)", family: "TOPO", maxNativeZoom: 16, bgHex: "#0a141e", tileClass: "wg-tile wg-tile-topo-tac", defaultLabelsOn: false, attribution: "OpenTopoMap (CC-BY-SA) / SRTM" },
  { id: "ESRI_TOPO", shortLabel: "Shaded Topo", fullLabel: "World Shaded Topographic Relief", family: "TOPO", maxNativeZoom: 17, bgHex: "#0d1721", tileClass: "wg-tile wg-tile-day", defaultLabelsOn: false, attribution: "Esri, USGS, NOAA, Garmin" },
  { id: "USGS_TOPO", shortLabel: "USGS Topo", fullLabel: "USGS National Map Hydro & Contours", family: "TOPO", maxNativeZoom: 16, bgHex: "#0d1721", tileClass: "wg-tile wg-tile-day", defaultLabelsOn: false, attribution: "USGS The National Map (Public Domain)" },
  { id: "ESRI_OCEAN", shortLabel: "Bathymetry", fullLabel: "Naval Ocean Bathymetry & Seafloor Relief", family: "NAVAL", maxNativeZoom: 13, bgHex: "#071829", tileClass: "wg-tile wg-tile-ocean", defaultLabelsOn: true, attribution: "Esri, GEBCO, NOAA, NatGeo" },
  { id: "ESRI_STREET", shortLabel: "Ops Street", fullLabel: "Operational World Street & Infrastructure", family: "DAYLIGHT", maxNativeZoom: 17, bgHex: "#0e1b26", tileClass: "wg-tile wg-tile-day", defaultLabelsOn: false, attribution: "Esri, HERE, Garmin, USGS" },
  { id: "ESRI_LIGHT", shortLabel: "Light Gray", fullLabel: "Academic Daylight Gray Canvas", family: "DAYLIGHT", maxNativeZoom: 16, bgHex: "#13202d", tileClass: "wg-tile wg-tile-day", defaultLabelsOn: true, attribution: "Esri, HERE, Garmin, OpenStreetMap" },
  { id: "OSM", shortLabel: "OSM Infra", fullLabel: "OpenStreetMap Infrastructure & Rail", family: "DAYLIGHT", maxNativeZoom: 18, bgHex: "#0b1520", tileClass: "wg-tile wg-tile-day", defaultLabelsOn: false, attribution: "OpenStreetMap contributors (ODbL)" },
] as const;

export const QUICK_BASEMAP_IDS: readonly BasemapStyle[] = [
  "VECTOR", "DARK", "ESRI_SAT", "OPENTOPO", "ESRI_OCEAN", "ESRI_LIGHT",
];

export interface MapOverlayToggles {
  readonly hybridLabels: boolean;
  readonly hillshade: boolean;
  readonly nauticalSeamarks: boolean;
  readonly sovereigntyBorders: boolean;
  readonly logisticsArcs: boolean;
  readonly chokepoints: boolean;
  readonly graticuleGrid: boolean;
  readonly miniMap: boolean;
}

export const DEFAULT_MAP_OVERLAYS: MapOverlayToggles = {
  hybridLabels: false,
  hillshade: false,
  nauticalSeamarks: false,
  sovereigntyBorders: true,
  logisticsArcs: false,
  chokepoints: true,
  graticuleGrid: true,
  miniMap: true,
};

export interface MapCapitalPin {
  readonly iso3: string;
  readonly name: string;
  readonly lat: number;
  readonly lon: number;
}

export interface MapCoalitionContext {
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly capitals: readonly MapCapitalPin[];
  readonly lsgByIso3: Readonly<Record<string, number>>;
  readonly isPeriphery: boolean;
}

export interface StrategicChokepoint {
  readonly id: string;
  readonly name: string;
  readonly kind: "NAVAL" | "LAND";
  readonly lat: number;
  readonly lon: number;
}

export const STRATEGIC_CHOKEPOINTS: readonly StrategicChokepoint[] = [
  { id: "suwalki", name: "Suwalki Gap", kind: "LAND", lat: 54.25, lon: 23.15 },
  { id: "giuk", name: "GIUK Gap", kind: "NAVAL", lat: 63.2, lon: -14.5 },
  { id: "danish", name: "Danish Straits", kind: "NAVAL", lat: 55.65, lon: 11.0 },
  { id: "turkish", name: "Turkish Straits", kind: "NAVAL", lat: 41.08, lon: 29.05 },
  { id: "suez", name: "Suez Canal", kind: "NAVAL", lat: 30.58, lon: 32.34 },
  { id: "bab", name: "Bab el-Mandeb", kind: "NAVAL", lat: 12.58, lon: 43.33 },
  { id: "hormuz", name: "Strait of Hormuz", kind: "NAVAL", lat: 26.56, lon: 56.25 },
  { id: "malacca", name: "Strait of Malacca", kind: "NAVAL", lat: 2.5, lon: 101.4 },
  { id: "taiwan_st", name: "Taiwan Strait", kind: "NAVAL", lat: 24.45, lon: 119.55 },
  { id: "bashi", name: "Bashi / Luzon Ch.", kind: "NAVAL", lat: 20.2, lon: 121.6 },
  { id: "miyako", name: "Miyako Strait", kind: "NAVAL", lat: 25.3, lon: 126.1 },
  { id: "tsushima", name: "Korea / Tsushima St.", kind: "NAVAL", lat: 34.35, lon: 129.3 },
  { id: "panama", name: "Panama Canal", kind: "NAVAL", lat: 9.08, lon: -79.68 },
  { id: "good_hope", name: "Cape of Good Hope", kind: "NAVAL", lat: -34.36, lon: 18.47 },
];

export interface TileSpec {
  readonly key: string;
  readonly url: string;
  readonly left: number;
  readonly top: number;
  readonly size: number;
}

export function getBasemapMeta(id: BasemapStyle): BasemapDescriptor {
  return BASEMAP_CATALOG.find((b) => b.id === id) ?? BASEMAP_CATALOG[0]!;
}

export function buildBasemapTileUrl(id: BasemapStyle, z: number, x: number, y: number): string {
  const sb = ["a", "b", "c"][(x + y) % 3] ?? "a";
  switch (id) {
    case "VECTOR": return "";
    case "DARK":
    case "DARK_CLEAN": return `https://services.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/${z}/${y}/${x}`;
    case "ESRI_SAT": return `https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/${z}/${y}/${x}`;
    case "EOX_S2": return `https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless-2020_3857/default/g/${z}/${y}/${x}.jpg`;
    case "OPENTOPO": return `https://${sb}.tile.opentopomap.org/${z}/${x}/${y}.png`;
    case "ESRI_TOPO": return `https://server.arcgisonline.com/ArcGIS/rest/services/World_Topo_Map/MapServer/tile/${z}/${y}/${x}`;
    case "USGS_TOPO": return `https://basemap.nationalmap.gov/arcgis/rest/services/USGSTopo/MapServer/tile/${z}/${y}/${x}`;
    case "ESRI_OCEAN": return `https://server.arcgisonline.com/ArcGIS/rest/services/Ocean/World_Ocean_Base/MapServer/tile/${z}/${y}/${x}`;
    case "ESRI_STREET": return `https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/${z}/${y}/${x}`;
    case "ESRI_LIGHT": return `https://services.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Base/MapServer/tile/${z}/${y}/${x}`;
    case "OSM": return `https://tile.openstreetmap.org/${z}/${x}/${y}.png`;
  }
}

export function buildLabelOverlayUrl(basemap: BasemapStyle, z: number, x: number, y: number): string {
  if (basemap === "DARK" || basemap === "DARK_CLEAN" || basemap === "VECTOR") {
    return `https://services.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Dark_Gray_Reference/MapServer/tile/${z}/${y}/${x}`;
  }
  if (basemap === "ESRI_LIGHT") {
    return `https://services.arcgisonline.com/ArcGIS/rest/services/Canvas/World_Light_Gray_Reference/MapServer/tile/${z}/${y}/${x}`;
  }
  return `https://services.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/${z}/${y}/${x}`;
}

export function computeTileGrid(
  cx: number, cy: number, w: number, h: number, zoom: number, maxNativeZoom: number,
  prefix: string, urlFn: (tz: number, wx: number, ty: number) => string,
): TileSpec[] {
  const tz = Math.min(zoom, maxNativeZoom);
  const scale = 2 ** (zoom - tz);
  const tilePx = 256 * scale;
  const m = 2 ** tz;
  const out: TileSpec[] = [];
  for (let tx = Math.floor((cx - w / 2) / tilePx); tx <= Math.floor((cx + w / 2) / tilePx); tx++) {
    for (let ty = Math.max(0, Math.floor((cy - h / 2) / tilePx)); ty <= Math.min(m - 1, Math.floor((cy + h / 2) / tilePx)); ty++) {
      const wx = ((tx % m) + m) % m;
      const url = urlFn(tz, wx, ty);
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
  const dot = Math.max(-1, Math.min(1, v1[0]! * v2[0]! + v1[1]! * v2[1]! + v1[2]! * v2[2]!));
  const om = Math.acos(dot);
  const sinOm = Math.sin(om);
  const segs: Array<Array<readonly [number, number]>> = [[]];
  for (let i = 0; i <= steps; i++) {
    const f = i / steps;
    const a = sinOm < 1e-6 ? 1 - f : Math.sin((1 - f) * om) / sinOm;
    const b = sinOm < 1e-6 ? f : Math.sin(f * om) / sinOm;
    const x = a * v1[0]! + b * v2[0]!, y = a * v1[1]! + b * v2[1]!, z = a * v1[2]! + b * v2[2]!;
    const pt: readonly [number, number] = [(Math.atan2(z, Math.hypot(x, y)) * 180) / Math.PI, (Math.atan2(y, x) * 180) / Math.PI];
    const cur = segs[segs.length - 1]!;
    if (cur.length > 0 && Math.abs(pt[1] - cur[cur.length - 1]![1]) > 170) segs.push([pt]);
    else cur.push(pt);
  }
  return segs.filter((s) => s.length >= 2);
}

export function initialBearingDeg(lat1: number, lon1: number, lat2: number, lon2: number): number {
  const r = Math.PI / 180;
  const dLon = (lon2 - lon1) * r;
  const y = Math.sin(dLon) * Math.cos(lat2 * r);
  const x = Math.cos(lat1 * r) * Math.sin(lat2 * r) - Math.sin(lat1 * r) * Math.cos(lat2 * r) * Math.cos(dLon);
  return (((Math.atan2(y, x) * 180) / Math.PI) + 360) % 360;
}

export function scaleBarMetrics(lat: number, zoom: number): { kmLabel: string; kmPx: number; nmLabel: string; nmPx: number } {
  const mPerPx = Math.max(0.5, (Math.cos((Math.max(-80, Math.min(80, lat)) * Math.PI) / 180) * 40075016.686) / (256 * 2 ** zoom));
  const targetM = mPerPx * 88;
  const stepsKm = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000];
  const km = stepsKm.find((s) => s * 1000 >= targetM * 0.55) ?? 5000;
  const nm = Math.max(1, Math.round(km / 1.852 >= 10 ? Math.round(km / 1.852 / 5) * 5 : km / 1.852));
  return { kmLabel: `${km} km`, kmPx: Math.round((km * 1000) / mPerPx), nmLabel: `${nm} nm`, nmPx: Math.round((nm * 1852) / mPerPx) };
}
