import React, { useState } from "react";
import {
  BASEMAP_CATALOG,
  QUICK_BASEMAP_IDS,
  getBasemapMeta,
  scaleBarMetrics,
  type MapCoalitionContext,
  type MapOverlayToggles,
} from "./mapCatalog.js";
import type { BasemapStyle, LandPoly, MapMode } from "./wargameClient.js";

export interface MapHudControlsProps {
  readonly basemap: BasemapStyle;
  readonly zoom: number;
  readonly centerLat: number;
  readonly centerLon: number;
  readonly cursor: { lat: number; lon: number } | null;
  readonly mapMode: MapMode;
  readonly rulerActive: boolean;
  readonly overlays: MapOverlayToggles;
  readonly landPolys: readonly LandPoly[];
  readonly coalition: MapCoalitionContext | undefined;
  readonly theaterLat: number;
  readonly theaterLon: number;
  readonly viewBoxDeg: { minLat: number; maxLat: number; minLon: number; maxLon: number };
  readonly onSelectBasemap: (bm: BasemapStyle) => void;
  readonly onToggleOverlay: (key: keyof MapOverlayToggles) => void;
  readonly onToggleRuler: () => void;
  readonly onClearRuler: () => void;
  readonly hasRulerLine: boolean;
  readonly onZoomDelta: (dz: number) => void;
  readonly onFitTheater: () => void;
  readonly onGlobalView: () => void;
  readonly onPanTo: (lat: number, lon: number) => void;
}

const OVERLAY_ITEMS: ReadonlyArray<{ key: keyof MapOverlayToggles; label: string }> = [
  { key: "hybridLabels", label: "Hybrid Borders & Labels" },
  { key: "hillshade", label: "3D Terrain Hillshade" },
  { key: "nauticalSeamarks", label: "Nautical Sea Lanes" },
  { key: "sovereigntyBorders", label: "Coalition States & Capitals" },
  { key: "logisticsArcs", label: "Boulding LSG Supply Arcs" },
  { key: "chokepoints", label: "14 Strategic Chokepoints" },
  { key: "graticuleGrid", label: "Lat/Lon Graticule Grid" },
  { key: "miniMap", label: "World Mini-Map Inset" },
];

export function MapHudControls(p: MapHudControlsProps): React.JSX.Element {
  const [layersOpen, setLayersOpen] = useState(false);
  const meta = getBasemapMeta(p.basemap);
  const sb = scaleBarMetrics(p.centerLat, p.zoom);
  const activeCount = OVERLAY_ITEMS.filter((it) => p.overlays[it.key]).length;
  const sideASet = new Set(p.coalition?.sideA ?? []);
  const sideBSet = new Set(p.coalition?.sideB ?? []);

  const miniW = 184;
  const miniH = 92;
  const mProj = (la: number, lo: number): [number, number] => [
    ((lo + 180) / 360) * miniW,
    ((82 - Math.max(-78, Math.min(82, la))) / 160) * miniH,
  ];
  const [vx1, vy1] = mProj(p.viewBoxDeg.maxLat, p.viewBoxDeg.minLon);
  const [vx2, vy2] = mProj(p.viewBoxDeg.minLat, p.viewBoxDeg.maxLon);
  const [tx, ty] = mProj(p.theaterLat, p.theaterLon);

  return (
    <>
      <div className="wg-map-tools" data-stop="1" role="toolbar" aria-label="Multi-Domain Map & GIS Controls">
        {QUICK_BASEMAP_IDS.map((id) => {
          const bm = getBasemapMeta(id);
          return (
            <button
              key={id}
              type="button"
              aria-pressed={p.basemap === id}
              className={p.basemap === id ? "wg-chip wg-chip-on" : "wg-chip"}
              title={bm.fullLabel}
              onClick={() => p.onSelectBasemap(id)}
            >
              {bm.shortLabel}
            </button>
          );
        })}

        <select
          aria-label="All 12 Multi-Domain Basemaps"
          className="wg-map-select"
          value={p.basemap}
          onChange={(e) => p.onSelectBasemap(e.target.value as BasemapStyle)}
        >
          {BASEMAP_CATALOG.map((bm) => (
            <option key={bm.id} value={bm.id}>
              [{bm.family}] {bm.fullLabel}
            </option>
          ))}
        </select>

        <button
          type="button"
          className={layersOpen ? "wg-chip wg-chip-on" : "wg-chip"}
          aria-expanded={layersOpen}
          onClick={() => setLayersOpen((v) => !v)}
        >
          GIS Layers ({activeCount})
        </button>

        <button
          type="button"
          aria-pressed={p.rulerActive}
          className={p.rulerActive ? "wg-chip wg-chip-on" : "wg-chip"}
          title="Geodesic 2-click range and bearing ruler (km, nm, azimuth)"
          onClick={p.onToggleRuler}
        >
          {p.rulerActive ? "Ruler ON" : "Ruler"}
        </button>
        {p.hasRulerLine && (
          <button type="button" className="wg-chip" onClick={p.onClearRuler} title="Clear geodesic ruler">
            Clr
          </button>
        )}

        <button type="button" className="wg-chip" aria-label="Zoom In" onClick={() => p.onZoomDelta(1)}>+</button>
        <button type="button" className="wg-chip" aria-label="Zoom Out" onClick={() => p.onZoomDelta(-1)}>-</button>
        <button type="button" className="wg-chip" onClick={p.onFitTheater} title="Zoom to active theater">Theater</button>
        <button type="button" className="wg-chip" onClick={p.onGlobalView} title="Global strategic overview (z=2)">World</button>
      </div>

      {layersOpen && (
        <div className="wg-gis-popover" data-stop="1" role="region" aria-label="GIS Overlay Toggles">
          <div className="wg-kv">
            <strong>WARGAMING GIS OVERLAYS</strong>
            <button type="button" className="wg-btn-xs" onClick={() => setLayersOpen(false)}>Close</button>
          </div>
          {OVERLAY_ITEMS.map((item) => (
            <label key={item.key} className="wg-chk">
              <input
                type="checkbox"
                checked={p.overlays[item.key]}
                onChange={() => p.onToggleOverlay(item.key)}
              />
              <span>{item.label}</span>
            </label>
          ))}
        </div>
      )}

      {p.overlays.miniMap && (
        <div className="wg-minimap" data-stop="1" title="Click anywhere on World Mini-Map to pan">
          <svg
            width={miniW}
            height={miniH}
            viewBox={`0 0 ${miniW} ${miniH}`}
            role="img"
            aria-label="Interactive World Overview Mini-Map"
            onClick={(e) => {
              const r = e.currentTarget.getBoundingClientRect();
              const sx = e.clientX - r.left;
              const sy = e.clientY - r.top;
              p.onPanTo(82 - (sy / miniH) * 160, (sx / miniW) * 360 - 180);
            }}
          >
            <rect width={miniW} height={miniH} fill="#050e18" />
            {p.landPolys.map((pl, idx) => {
              const iso = pl.iso3 ?? "";
              const f = sideASet.has(iso) ? "#1d6fa5" : sideBSet.has(iso) ? "#992638" : "#1d334a";
              return (
                <polygon
                  key={idx}
                  points={pl.coords.map(([la, lo]) => mProj(la, lo).join(",")).join(" ")}
                  fill={f}
                  stroke="#2b4865"
                  strokeWidth={0.35}
                />
              );
            })}
            <circle cx={tx} cy={ty} r={3} fill="#fde047" stroke="#050e18" strokeWidth={0.8} />
            <rect
              x={Math.max(0, Math.min(vx1, vx2))}
              y={Math.max(0, Math.min(vy1, vy2))}
              width={Math.max(6, Math.min(miniW, Math.abs(vx2 - vx1)))}
              height={Math.max(5, Math.min(miniH, Math.abs(vy2 - vy1)))}
              fill="rgba(56, 189, 248, 0.14)"
              stroke="#38bdf8"
              strokeWidth={1.2}
            />
          </svg>
        </div>
      )}

      <div className="wg-map-hud" data-stop="1">
        <div className="wg-hud-left">
          <span>
            <strong>{p.rulerActive ? "MEASURE" : p.mapMode}</strong>{" "}
            {p.rulerActive ? "(Click 2 points for geodesic km/nm/bearing)" : p.mapMode === "SELECT" ? "(Shift+Click move)" : "(Click map)"}
          </span>
          <span className="wg-scale-wrap" aria-label={`Map scale ${sb.kmLabel} and ${sb.nmLabel}`}>
            <span className="wg-scale-line" style={{ width: `${Math.min(125, Math.max(24, sb.kmPx))}px` }} />
            <span>{sb.kmLabel} / {sb.nmLabel}</span>
          </span>
        </div>
        <span>
          [{meta.family}] z{p.zoom} |{" "}
          {p.cursor
            ? `${Math.abs(p.cursor.lat).toFixed(3)}${p.cursor.lat >= 0 ? "N" : "S"}, ${Math.abs(p.cursor.lon).toFixed(3)}${p.cursor.lon >= 0 ? "E" : "W"}`
            : "Pan/Zoom"}{" "}
          | {meta.attribution}
        </span>
      </div>
    </>
  );
}
