import React, { useEffect, useRef, useState } from "react";
import { sidcDataUri, type BasemapStyle, type CopResponseData, type CopTrackDto, type CopUnitDto, type LandPoly, type MapMode } from "./wargameClient.js";

const TILE = 256;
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

export function WorldMapViewport(p: WorldMapProps): React.JSX.Element {
  const boxRef = useRef<HTMLDivElement | null>(null);
  const [sz, setSz] = useState({ w: 960, h: 640 });
  const [ctr, setCtr] = useState({ lat: 54.68, lon: 20.85 });
  const [zoom, setZoom] = useState(7);
  const [cur, setCur] = useState<{ lat: number; lon: number } | null>(null);
  const drag = useRef<{ x: number; y: number; wx: number; wy: number; moved: boolean } | null>(null);
  const tid = p.cop?.theater.id ?? "";

  useEffect(() => {
    if (p.cop?.theater) {
      setCtr({ lat: p.cop.theater.center_lat, lon: p.cop.theater.center_lon });
      setZoom(p.cop.theater.default_zoom);
    }
  }, [tid]);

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

  const cx = lonX(ctr.lon, zoom);
  const cy = latY(ctr.lat, zoom);
  const proj = (la: number, lo: number): [number, number] => [lonX(lo, zoom) - cx + sz.w / 2, latY(la, zoom) - cy + sz.h / 2];
  const unproj = (sx: number, sy: number) => ({
    lat: cLat(yLat(cy + sy - sz.h / 2, zoom)),
    lon: Math.max(-180, Math.min(180, xLon(cx + sx - sz.w / 2, zoom))),
  });

  const units: readonly CopUnitDto[] = p.cop?.truth_units ?? p.cop?.own_units ?? [];
  const tracks: readonly CopTrackDto[] = p.cop?.sensor_tracks ?? [];
  const selU = units.find((u) => u.entity_id === p.selectedUnitId) ?? null;

  const tiles: Array<{ k: string; u: string; l: number; t: number }> = [];
  if (p.basemap !== "VECTOR") {
    const m = 2 ** zoom;
    for (let tx = Math.floor((cx - sz.w / 2) / TILE); tx <= Math.floor((cx + sz.w / 2) / TILE); tx++) {
      for (let ty = Math.max(0, Math.floor((cy - sz.h / 2) / TILE)); ty <= Math.min(m - 1, Math.floor((cy + sz.h / 2) / TILE)); ty++) {
        const wx = ((tx % m) + m) % m;
        const sb = ["a", "b", "c"][(wx + ty) % 3] ?? "a";
        const u = p.basemap === "DARK" ? `https://${sb}.basemaps.cartocdn.com/dark_all/${zoom}/${wx}/${ty}.png` : `https://tile.openstreetmap.org/${zoom}/${wx}/${ty}.png`;
        tiles.push({ k: `${zoom}-${tx}-${ty}`, u, l: tx * TILE - cx + sz.w / 2, t: ty * TILE - cy + sz.h / 2 });
      }
    }
  }

  return (
    <div
      ref={boxRef}
      className="wg-map"
      onPointerDown={(e) => {
        if (!(e.target as HTMLElement).closest("[data-stop]")) drag.current = { x: e.clientX, y: e.clientY, wx: cx, wy: cy, moved: false };
      }}
      onPointerMove={(e) => {
        const rect = boxRef.current?.getBoundingClientRect();
        if (rect) setCur(unproj(e.clientX - rect.left, e.clientY - rect.top));
        const d = drag.current;
        if (!d) return;
        const dx = e.clientX - d.x;
        const dy = e.clientY - d.y;
        if (Math.hypot(dx, dy) > 4) d.moved = true;
        if (d.moved) setCtr({ lat: cLat(yLat(d.wy - dy, zoom)), lon: Math.max(-180, Math.min(180, xLon(d.wx - dx, zoom))) });
      }}
      onPointerUp={(e) => {
        const d = drag.current;
        drag.current = null;
        if (!d || d.moved || !boxRef.current || (e.target as HTMLElement).closest("[data-mk]")) return;
        const rect = boxRef.current.getBoundingClientRect();
        const g = unproj(e.clientX - rect.left, e.clientY - rect.top);
        if (p.mapMode === "MOVE" || p.mapMode === "DEPLOY" || e.shiftKey) p.onMapAction(g.lat, g.lon);
      }}
      onWheel={(e) => { e.preventDefault(); setZoom((z) => Math.max(3, Math.min(11, z + (e.deltaY < 0 ? 1 : -1)))); }}
    >
      {tiles.map((t) => (
        <img
          key={t.k}
          src={t.u}
          alt=""
          draggable={false}
          className={p.basemap === "OSM" ? "wg-tile wg-tile-osm" : "wg-tile"}
          style={{ left: `${t.l}px`, top: `${t.t}px` }}
          onError={(ev) => { (ev.currentTarget as HTMLImageElement).style.display = "none"; }}
        />
      ))}

      <svg className="wg-overlay" viewBox={`0 0 ${sz.w} ${sz.h}`}>
        {p.landPolys.map((pl, i) => (
          <polygon
            key={i}
            points={pl.coords.map(([la, lo]) => proj(la, lo).join(",")).join(" ")}
            fill={p.basemap === "VECTOR" ? "#162433" : "rgba(38,68,98,0.16)"}
            stroke={p.basemap === "VECTOR" ? "#3b5f82" : "rgba(92,164,230,0.45)"}
            strokeWidth={p.basemap === "VECTOR" ? 1.5 : 1}
          />
        ))}

        {(p.cop?.theater.bases ?? []).map((b) => {
          const [bx, by] = proj(b.lat_deg, b.lon_deg);
          return (
            <g key={b.name} transform={`translate(${bx},${by})`}>
              <rect x={-5} y={-5} width={10} height={10} fill="#0c1520" stroke={b.faction_id === 1 ? "#5bc0ff" : "#ff7b7b"} strokeWidth={1.6} transform="rotate(45)" />
              <text y={-9} textAnchor="middle" className="wg-base-lbl">{b.name}</text>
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
          const [x1, y1] = proj(s.from_lat, s.from_lon);
          const [x2, y2] = proj(s.to_lat, s.to_lon);
          return (
            <g key={`sv-${s.tick}-${i}`}>
              <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={s.shooter_faction === 1 ? "#38bdf8" : "#f87171"} strokeWidth={2.2} strokeDasharray="6 3" />
              <circle cx={x2} cy={y2} r={7} fill="rgba(251,146,60,0.35)" stroke="#fb923c" strokeWidth={1.5} />
            </g>
          );
        })}

        {tracks.map((t) => {
          const [tx, ty] = proj(t.lat_deg, t.lon_deg);
          const cep = Math.max(10, kmPx(t.cep_m / 1000, t.lat_deg, zoom));
          return (
            <g key={`t-${t.track_id}-${t.observer_faction_id}`} data-mk="1" className="wg-marker" transform={`translate(${tx},${ty})`} onClick={(e) => { e.stopPropagation(); p.onSelectTrack(t.track_id); }}>
              <ellipse rx={cep} ry={cep * 0.65} fill="rgba(248,113,113,0.12)" stroke="#f87171" strokeDasharray="3 2" />
              {p.selectedTrackId === t.track_id && <circle r={17} fill="none" stroke="#facc15" strokeWidth={2} />}
              <polygon points="0,-10 10,0 0,10 -10,0" fill="#7f1d1d" stroke="#fca5a5" strokeWidth={1.8} />
              <text y={21} textAnchor="middle" className="wg-trk-lbl">TRK-{t.track_id} ({Math.round(t.confidence * 100)}%)</text>
            </g>
          );
        })}

        {units.map((u) => {
          if (u.hull_count <= 0) return null;
          const [ux, uy] = proj(u.lat_deg, u.lon_deg);
          const hp = Math.max(0, Math.min(1, u.hull_count / Math.max(1, u.initial_hulls)));
          return (
            <g
              key={u.entity_id}
              data-mk="1"
              className="wg-marker"
              transform={`translate(${ux},${uy})`}
              onClick={(e) => {
                e.stopPropagation();
                if (u.faction_id !== (p.cop?.role === "RedCommand" ? 2 : 1) && p.cop?.role !== "WhiteCellAdjudicator") p.onSelectTrack(u.entity_id);
                else p.onSelectUnit(u.entity_id);
              }}
            >
              {p.selectedUnitId === u.entity_id && <rect x={-19} y={-19} width={38} height={38} rx={6} fill="none" stroke="#38bdf8" strokeWidth={2.2} />}
              <image href={sidcDataUri(u.sidc_2525e)} x={-15} y={-15} width={30} height={30} />
              <rect x={-15} y={17} width={30} height={3.5} fill="#0b111a" />
              <rect x={-15} y={17} width={30 * hp} height={3.5} fill={hp > 0.5 ? "#34d399" : "#f59e0b"} />
              <text y={29} textAnchor="middle" className="wg-unit-lbl">{u.callsign}</text>
            </g>
          );
        })}
      </svg>

      <div className="wg-map-tools" data-stop="1">
        {(["DARK", "OSM", "VECTOR"] as const).map((b) => (
          <button key={b} type="button" className={p.basemap === b ? "wg-chip wg-chip-on" : "wg-chip"} onClick={() => p.onBasemapChange(b)}>{b}</button>
        ))}
        <button type="button" className="wg-chip" onClick={() => setZoom((z) => Math.min(11, z + 1))}>+</button>
        <button type="button" className="wg-chip" onClick={() => setZoom((z) => Math.max(3, z - 1))}>-</button>
        <button type="button" className="wg-chip" onClick={() => p.cop && (setCtr({ lat: p.cop.theater.center_lat, lon: p.cop.theater.center_lon }), setZoom(p.cop.theater.default_zoom))}>Fit</button>
      </div>

      <div className="wg-map-hud" data-stop="1">
        <span><strong>{p.mapMode}</strong> {p.mapMode === "SELECT" ? "(Shift+Click map to move)" : "(Click map)"}</span>
        <span>z{zoom} | {cur ? `${cur.lat.toFixed(3)}N, ${cur.lon.toFixed(3)}E` : "Pan/Zoom"}</span>
      </div>
    </div>
  );
}
