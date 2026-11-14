import React, { useEffect, useRef, useState } from "react";
import { MapHudControls } from "./MapHudControls.js";
import { MapStrategicOverlays } from "./MapStrategicOverlays.js";
import {
  DEFAULT_MAP_OVERLAYS, buildBasemapTileUrl, buildLabelOverlayUrl, computeTileGrid, getBasemapMeta,
  type MapCoalitionContext, type MapOverlayToggles, type TileSpec,
} from "./mapCatalog.js";
import {
  sidcDataUri, type BasemapStyle, type CopResponseData, type CopTrackDto,
  type CopUnitDto, type LandPoly, type MapMode,
} from "./wargameClient.js";

const TILE = 256;
const MIN_ZOOM = 2;
const MAX_ZOOM = 16;
const cLat = (v: number): number => Math.max(-82, Math.min(82, v));
const lonX = (lon: number, z: number): number => ((lon + 180) / 360) * TILE * 2 ** z;
const latY = (lat: number, z: number): number => {
  const r = (cLat(lat) * Math.PI) / 180;
  return ((1 - Math.log(Math.tan(r) + 1 / Math.cos(r)) / Math.PI) / 2) * TILE * 2 ** z;
};
const xLon = (wx: number, z: number): number => (wx / (TILE * 2 ** z)) * 360 - 180;
const yLat = (wy: number, z: number): number => (180 / Math.PI) * Math.atan(Math.sinh(Math.PI * (1 - (2 * wy) / (TILE * 2 ** z))));
const kmPx = (km: number, lat: number, z: number): number =>
  Math.max(4, (km * 1000) / Math.max(1, (Math.cos((cLat(lat) * Math.PI) / 180) * 40075016.686) / (TILE * 2 ** z)));

export interface WorldMapProps {
  readonly cop: CopResponseData | null;
  readonly landPolys: readonly LandPoly[];
  readonly coalition?: MapCoalitionContext;
  readonly standbyNotice?: string;
  readonly selectedUnitId: number | null;
  readonly selectedTrackId: number | null;
  readonly weaponRangeKm: number;
  readonly mapMode: MapMode;
  readonly basemap: BasemapStyle;
  readonly onBasemapChange: (b: BasemapStyle) => void;
  readonly onSelectUnit: (id: number) => void;
  readonly onSelectTrack: (id: number) => void;
  readonly onMapAction: (lat: number, lon: number) => void;
}

const renderTiles = (tiles: readonly TileSpec[], cls: string) =>
  tiles.map((t) => (
    <img key={t.key} src={t.url} alt="" draggable={false} className={cls} style={{ left: `${t.left}px`, top: `${t.top}px`, width: `${t.size}px`, height: `${t.size}px` }} onError={(ev) => { (ev.currentTarget as HTMLImageElement).style.display = "none"; }} />
  ));

interface UnitCluster { readonly x: number; readonly y: number; readonly factionId: number; readonly members: CopUnitDto[]; readonly hulls: number }

function clusterUnits(units: readonly CopUnitDto[], proj: (la: number, lo: number) => [number, number], zoom: number): UnitCluster[] {
  const active = units.filter((u) => u.hull_count > 0);
  if (zoom >= 8) return active.map((u) => { const [x, y] = proj(u.lat_deg, u.lon_deg); return { x, y, factionId: u.faction_id, members: [u], hulls: u.hull_count }; });
  const clusters: UnitCluster[] = [];
  for (const u of active) {
    const [ux, uy] = proj(u.lat_deg, u.lon_deg);
    const hit = clusters.find((c) => c.factionId === u.faction_id && Math.hypot(c.x - ux, c.y - uy) < 32);
    if (hit) { hit.members.push(u); (hit as { hulls: number }).hulls += u.hull_count; }
    else clusters.push({ x: ux, y: uy, factionId: u.faction_id, members: [u], hulls: u.hull_count });
  }
  return clusters;
}

export function WorldMapViewport(p: WorldMapProps): React.JSX.Element {
  const boxRef = useRef<HTMLDivElement | null>(null);
  const [sz, setSz] = useState({ w: 960, h: 640 });
  const [ctr, setCtr] = useState({ lat: 54.68, lon: 20.85 });
  const [zoom, setZoom] = useState(6);
  const [cur, setCur] = useState<{ lat: number; lon: number } | null>(null);
  const [hoverUnitId, setHoverUnitId] = useState<number | null>(null);
  const [overlays, setOverlays] = useState<MapOverlayToggles>(DEFAULT_MAP_OVERLAYS);
  const [rulerActive, setRulerActive] = useState(false);
  const [rulerA, setRulerA] = useState<{ lat: number; lon: number } | null>(null);
  const [rulerB, setRulerB] = useState<{ lat: number; lon: number } | null>(null);
  const drag = useRef<{ x: number; y: number; wx: number; wy: number; moved: boolean } | null>(null);
  const tid = p.cop?.theater.id ?? "";

  useEffect(() => {
    if (p.cop?.theater) {
      setCtr({ lat: p.cop.theater.center_lat, lon: p.cop.theater.center_lon });
      setZoom(Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, p.cop.theater.default_zoom)));
    }
  }, [tid, p.cop?.theater.center_lat, p.cop?.theater.center_lon]);

  useEffect(() => {
    const el = boxRef.current;
    if (!el) return;
    const ro = new ResizeObserver((es) => {
      const r = es[0]?.contentRect;
      if (r && r.width > 80 && r.height > 80) setSz({ w: r.width, h: r.height });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const meta = getBasemapMeta(p.basemap);
  const cx = lonX(ctr.lon, zoom), cy = latY(ctr.lat, zoom);
  const proj = (la: number, lo: number): [number, number] => [lonX(lo, zoom) - cx + sz.w / 2, latY(la, zoom) - cy + sz.h / 2];
  const unproj = (sx: number, sy: number) => ({ lat: cLat(yLat(cy + sy - sz.h / 2, zoom)), lon: Math.max(-180, Math.min(180, xLon(cx + sx - sz.w / 2, zoom))) });

  const units: readonly CopUnitDto[] = p.cop?.truth_units ?? p.cop?.own_units ?? [];
  const tracks: readonly CopTrackDto[] = p.cop?.sensor_tracks ?? [];
  const selU = units.find((u) => u.entity_id === p.selectedUnitId) ?? null;
  const unitClusters = clusterUnits(units, proj, zoom);

  const baseTiles = p.basemap === "VECTOR" ? [] : computeTileGrid(cx, cy, sz.w, sz.h, zoom, meta.maxNativeZoom, p.basemap, (tz, wx, ty) => buildBasemapTileUrl(p.basemap, tz, wx, ty));
  const hillTiles = overlays.hillshade && p.basemap !== "VECTOR" ? computeTileGrid(cx, cy, sz.w, sz.h, zoom, 13, "HILL", (tz, wx, ty) => `https://services.arcgisonline.com/ArcGIS/rest/services/Elevation/World_Hillshade/MapServer/tile/${tz}/${ty}/${wx}`) : [];
  const seamarkTiles = overlays.nauticalSeamarks && zoom >= 4 ? computeTileGrid(cx, cy, sz.w, sz.h, zoom, 16, "SEA", (tz, wx, ty) => `https://tiles.openseamap.org/seamark/${tz}/${wx}/${ty}.png`) : [];
  const labelTiles = overlays.hybridLabels ? computeTileGrid(cx, cy, sz.w, sz.h, zoom, 16, "LBL", (tz, wx, ty) => buildLabelOverlayUrl(p.basemap, tz, wx, ty)) : [];
  const tl = unproj(0, 0), br = unproj(sz.w, sz.h);

  return (
    <div
      ref={boxRef} className="wg-map" style={{ background: meta.bgHex }}
      onPointerDown={(e) => { if (!(e.target as HTMLElement).closest("[data-stop]")) drag.current = { x: e.clientX, y: e.clientY, wx: cx, wy: cy, moved: false }; }}
      onPointerMove={(e) => {
        const rect = boxRef.current?.getBoundingClientRect();
        if (rect) setCur(unproj(e.clientX - rect.left, e.clientY - rect.top));
        const d = drag.current;
        if (!d) return;
        const dx = e.clientX - d.x, dy = e.clientY - d.y;
        if (Math.hypot(dx, dy) > 4) d.moved = true;
        if (d.moved) setCtr({ lat: cLat(yLat(d.wy - dy, zoom)), lon: Math.max(-180, Math.min(180, xLon(d.wx - dx, zoom))) });
      }}
      onPointerUp={(e) => {
        const d = drag.current; drag.current = null;
        if (!d || d.moved || !boxRef.current || (e.target as HTMLElement).closest("[data-mk]")) return;
        const rect = boxRef.current.getBoundingClientRect();
        const g = unproj(e.clientX - rect.left, e.clientY - rect.top);
        if (rulerActive) { if (!rulerA || rulerB) { setRulerA(g); setRulerB(null); } else setRulerB(g); return; }
        if (p.mapMode === "MOVE" || p.mapMode === "DEPLOY" || e.shiftKey) p.onMapAction(g.lat, g.lon);
      }}
      onWheel={(e) => { e.preventDefault(); setZoom((z) => Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, z + (e.deltaY < 0 ? 1 : -1)))); }}
    >
      {renderTiles(baseTiles, meta.tileClass)}
      {renderTiles(hillTiles, "wg-tile wg-tile-hill")}
      {renderTiles(seamarkTiles, "wg-tile wg-tile-ovl")}
      {renderTiles(labelTiles, "wg-tile wg-tile-ovl")}
      {p.standbyNotice && <div className="wg-map-standby-note" data-stop="1">{p.standbyNotice}</div>}

      <svg className="wg-overlay" viewBox={`0 0 ${sz.w} ${sz.h}`}>
        <MapStrategicOverlays
          width={sz.w} height={sz.h} zoom={zoom} basemap={p.basemap} overlays={overlays}
          landPolys={p.landPolys} coalition={p.coalition}
          theaterLat={p.cop?.theater.center_lat ?? ctr.lat} theaterLon={p.cop?.theater.center_lon ?? ctr.lon}
          measureStart={rulerA} measureEnd={rulerB ?? (rulerActive && rulerA ? cur : null)}
          proj={proj} unproj={unproj}
        />

        {(p.cop?.theater.bases ?? []).map((b) => {
          const [bx, by] = proj(b.lat_deg, b.lon_deg);
          return (
            <g key={b.name} transform={`translate(${bx},${by})`}>
              <title>{b.name}</title>
              <rect x={-5} y={-5} width={10} height={10} fill="#0c1520" stroke={b.faction_id === 1 ? "#5bc0ff" : "#ff7b7b"} strokeWidth={1.6} transform="rotate(45)" />
              {zoom >= 7 && <text y={-9} textAnchor="middle" className="wg-base-lbl">{b.name}</text>}
            </g>
          );
        })}

        {selU && (() => {
          const [ux, uy] = proj(selU.lat_deg, selU.lon_deg);
          return (
            <g>
              <circle cx={ux} cy={uy} r={kmPx(selU.sensor_range_km, selU.lat_deg, zoom)} fill="rgba(56,189,248,0.05)" stroke="#38bdf8" strokeDasharray="6 4" />
              {p.weaponRangeKm > 0 && <circle cx={ux} cy={uy} r={kmPx(p.weaponRangeKm, selU.lat_deg, zoom)} fill="rgba(245,158,11,0.05)" stroke="#f59e0b" strokeDasharray="3 3" />}
            </g>
          );
        })()}

        {(p.cop?.recent_salvos ?? []).map((s, i) => {
          const [x1, y1] = proj(s.from_lat, s.from_lon), [x2, y2] = proj(s.to_lat, s.to_lon);
          return (
            <g key={`sv-${s.tick}-${i}`}>
              <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={s.shooter_faction === 1 ? "#38bdf8" : "#f87171"} strokeWidth={2.2} strokeDasharray="6 3" />
              <circle cx={x2} cy={y2} r={7} fill="rgba(251,146,60,0.35)" stroke="#fb923c" strokeWidth={1.5} />
            </g>
          );
        })}

        {tracks.map((t) => {
          const [tx, ty] = proj(t.lat_deg, t.lon_deg), cep = Math.max(10, kmPx(t.cep_m / 1000, t.lat_deg, zoom));
          return (
            <g key={`t-${t.track_id}-${t.observer_faction_id}`} data-mk="1" className="wg-marker" transform={`translate(${tx},${ty})`} onClick={(e) => { e.stopPropagation(); p.onSelectTrack(t.track_id); }}>
              <title>{`Track #${t.track_id} (${Math.round(t.confidence * 100)}%)`}</title>
              <ellipse rx={cep} ry={cep * 0.65} fill="rgba(248,113,113,0.12)" stroke="#f87171" strokeDasharray="3 2" />
              {p.selectedTrackId === t.track_id && <circle r={17} fill="none" stroke="#facc15" strokeWidth={2} />}
              <polygon points="0,-10 10,0 0,10 -10,0" fill="#7f1d1d" stroke="#fca5a5" strokeWidth={1.8} />
              {(zoom >= 8 || p.selectedTrackId === t.track_id) && <text y={21} textAnchor="middle" className="wg-trk-lbl">TRK-{t.track_id}</text>}
            </g>
          );
        })}

        {unitClusters.map((cl) => {
          const lead = cl.members[0]!;
          if (cl.members.length > 1) {
            const isA = cl.factionId === 1;
            return (
              <g key={`cl-${lead.entity_id}`} data-mk="1" className="wg-marker" transform={`translate(${cl.x},${cl.y})`} onClick={(e) => {
                e.stopPropagation(); p.onSelectUnit(lead.entity_id); setCtr({ lat: lead.lat_deg, lon: lead.lon_deg }); setZoom((z) => Math.min(MAX_ZOOM, Math.max(8, z + 2)));
              }}>
                <title>{`[${isA ? "Side A" : "Side B"}] ${cl.members.length} formations (${cl.hulls} hulls) -- click to expand`}</title>
                {isA ? <rect x={-16} y={-14} width={32} height={28} rx={6} fill="#0e2a47" stroke="#60a5fa" strokeWidth={2} />
                  : <polygon points="0,-17 18,0 0,17 -18,0" fill="#421219" stroke="#f87171" strokeWidth={2} />}
                <text y={4} textAnchor="middle" className="wg-unit-lbl">{`${isA ? "A" : "B"}x${cl.members.length}`}</text>
              </g>
            );
          }
          const hp = Math.max(0, Math.min(1, lead.hull_count / Math.max(1, lead.initial_hulls)));
          const showLbl = zoom >= 9 || p.selectedUnitId === lead.entity_id || hoverUnitId === lead.entity_id;
          return (
            <g key={lead.entity_id} data-mk="1" className="wg-marker" transform={`translate(${cl.x},${cl.y})`}
              onMouseEnter={() => setHoverUnitId(lead.entity_id)} onMouseLeave={() => setHoverUnitId((v) => (v === lead.entity_id ? null : v))}
              onClick={(e) => {
                e.stopPropagation();
                if (lead.faction_id !== (p.cop?.role === "RedCommand" ? 2 : 1) && p.cop?.role !== "WhiteCellAdjudicator") p.onSelectTrack(lead.entity_id);
                else p.onSelectUnit(lead.entity_id);
              }}>
              <title>{`[${lead.faction_id === 1 ? "Side A" : "Side B"}] ${lead.callsign} (${lead.hull_count}/${lead.initial_hulls} hulls)`}</title>
              {p.selectedUnitId === lead.entity_id && <rect x={-19} y={-19} width={38} height={38} rx={6} fill="none" stroke="#38bdf8" strokeWidth={2.2} />}
              <image href={sidcDataUri(lead.sidc_2525e)} x={-15} y={-15} width={30} height={30} />
              <rect x={-15} y={17} width={30} height={3.5} fill="#0b111a" />
              <rect x={-15} y={17} width={30 * hp} height={3.5} fill={hp > 0.5 ? "#34d399" : "#f59e0b"} />
              {showLbl && <text y={29} textAnchor="middle" className="wg-unit-lbl">{lead.callsign}</text>}
            </g>
          );
        })}
      </svg>

      <MapHudControls
        basemap={p.basemap} zoom={zoom} centerLat={ctr.lat} centerLon={ctr.lon} cursor={cur}
        mapMode={p.mapMode} rulerActive={rulerActive} overlays={overlays} landPolys={p.landPolys} coalition={p.coalition}
        theaterLat={p.cop?.theater.center_lat ?? ctr.lat} theaterLon={p.cop?.theater.center_lon ?? ctr.lon}
        viewBoxDeg={{ minLat: Math.min(tl.lat, br.lat), maxLat: Math.max(tl.lat, br.lat), minLon: Math.min(tl.lon, br.lon), maxLon: Math.max(tl.lon, br.lon) }}
        onSelectBasemap={(next) => { p.onBasemapChange(next); setOverlays((prev) => ({ ...prev, hybridLabels: getBasemapMeta(next).defaultLabelsOn })); }}
        onToggleOverlay={(k) => setOverlays((prev) => ({ ...prev, [k]: !prev[k] }))}
        onToggleRuler={() => setRulerActive((v) => !v)}
        onClearRuler={() => { setRulerA(null); setRulerB(null); }}
        hasRulerLine={rulerA !== null}
        onZoomDelta={(dz) => setZoom((z) => Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, z + dz)))}
        onFitTheater={() => p.cop && (setCtr({ lat: p.cop.theater.center_lat, lon: p.cop.theater.center_lon }), setZoom(Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, p.cop.theater.default_zoom))))}
        onGlobalView={() => { setCtr({ lat: 22, lon: 15 }); setZoom(2); }}
        onPanTo={(lat, lon) => setCtr({ lat: cLat(lat), lon: Math.max(-180, Math.min(180, lon)) })}
      />
    </div>
  );
}
