import React from "react";
import {
  STRATEGIC_CHOKEPOINTS,
  greatCircleSegments,
  initialBearingDeg,
  type MapCoalitionContext,
  type MapOverlayToggles,
} from "./mapCatalog.js";
import { geoDistKm, type BasemapStyle, type LandPoly } from "./wargameClient.js";

export interface MapStrategicOverlaysProps {
  readonly width: number;
  readonly height: number;
  readonly zoom: number;
  readonly basemap: BasemapStyle;
  readonly overlays: MapOverlayToggles;
  readonly landPolys: readonly LandPoly[];
  readonly coalition: MapCoalitionContext | undefined;
  readonly theaterLat: number;
  readonly theaterLon: number;
  readonly measureStart: { lat: number; lon: number } | null;
  readonly measureEnd: { lat: number; lon: number } | null;
  readonly proj: (lat: number, lon: number) => [number, number];
  readonly unproj: (sx: number, sy: number) => { lat: number; lon: number };
}

export function MapStrategicOverlays(p: MapStrategicOverlaysProps): React.JSX.Element {
  const sideASet = new Set(p.coalition?.sideA ?? []);
  const sideBSet = new Set(p.coalition?.sideB ?? []);
  const neuSet = new Set(p.coalition?.neutrals ?? []);
  const isVec = p.basemap === "VECTOR";

  const topLeft = p.unproj(0, 0);
  const botRight = p.unproj(p.width, p.height);
  const gridStep = p.zoom <= 3 ? 30 : p.zoom <= 5 ? 10 : p.zoom <= 7 ? 5 : p.zoom <= 10 ? 1 : 0.25;

  const latLines: number[] = [];
  const lonLines: number[] = [];
  if (p.overlays.graticuleGrid) {
    const minLat = Math.max(-80, Math.floor(Math.min(topLeft.lat, botRight.lat) / gridStep) * gridStep);
    const maxLat = Math.min(80, Math.ceil(Math.max(topLeft.lat, botRight.lat) / gridStep) * gridStep);
    for (let la = minLat; la <= maxLat + 1e-6 && latLines.length < 32; la += gridStep) latLines.push(Number(la.toFixed(2)));
    const minLon = Math.max(-180, Math.floor(Math.min(topLeft.lon, botRight.lon) / gridStep) * gridStep);
    const maxLon = Math.min(180, Math.ceil(Math.max(topLeft.lon, botRight.lon) / gridStep) * gridStep);
    for (let lo = minLon; lo <= maxLon + 1e-6 && lonLines.length < 36; lo += gridStep) lonLines.push(Number(lo.toFixed(2)));
  }

  const activeCapitals = (p.coalition?.capitals ?? []).filter(
    (c) => sideASet.has(c.iso3) || sideBSet.has(c.iso3) || neuSet.has(c.iso3),
  );

  return (
    <g className="wg-gis-layer">
      {p.landPolys.map((pl, i) => {
        const iso = pl.iso3 ?? "";
        const inA = iso !== "" && sideASet.has(iso);
        const inB = iso !== "" && sideBSet.has(iso);
        const inN = iso !== "" && neuSet.has(iso);
        const hasRole = inA || inB || inN;
        if (!isVec && (!p.overlays.sovereigntyBorders || !hasRole)) return null;

        let fill = isVec ? "#142435" : "none";
        let stroke = isVec ? "#35597c" : "none";
        let sw = isVec ? 1.1 : 0;
        let dash: string | undefined;
        if (p.overlays.sovereigntyBorders && hasRole) {
          if (inA) {
            fill = isVec ? "rgba(22, 78, 128, 0.78)" : "rgba(56, 189, 248, 0.17)";
            stroke = "#38bdf8";
            sw = 1.65;
          } else if (inB) {
            fill = isVec ? "rgba(112, 28, 42, 0.78)" : "rgba(248, 113, 113, 0.18)";
            stroke = "#f87171";
            sw = 1.65;
          } else {
            fill = isVec ? "rgba(78, 66, 22, 0.65)" : "rgba(251, 191, 36, 0.13)";
            stroke = "#fbbf24";
            sw = 1.35;
            dash = "4 3";
          }
        }
        const pts = pl.coords.map(([la, lo]) => p.proj(la, lo).join(",")).join(" ");
        return <polygon key={`lp-${i}`} points={pts} fill={fill} stroke={stroke} strokeWidth={sw} strokeDasharray={dash} />;
      })}

      {p.overlays.graticuleGrid && (
        <g pointerEvents="none">
          {latLines.map((la) => {
            const [, y] = p.proj(la, 0);
            if (y < 0 || y > p.height) return null;
            return (
              <g key={`glat-${la}`}>
                <line x1={0} y1={y} x2={p.width} y2={y} stroke="rgba(125, 179, 228, 0.16)" strokeDasharray="3 5" />
                <text x={6} y={y - 3} className="wg-grid-lbl">{la >= 0 ? `${la}N` : `${Math.abs(la)}S`}</text>
              </g>
            );
          })}
          {lonLines.map((lo) => {
            const [x] = p.proj(0, lo);
            if (x < 0 || x > p.width) return null;
            return (
              <g key={`glon-${lo}`}>
                <line x1={x} y1={0} x2={x} y2={p.height} stroke="rgba(125, 179, 228, 0.16)" strokeDasharray="3 5" />
                <text x={x + 3} y={42} className="wg-grid-lbl">{lo >= 0 ? `${lo}E` : `${Math.abs(lo)}W`}</text>
              </g>
            );
          })}
        </g>
      )}

      {p.overlays.logisticsArcs && activeCapitals.map((cap) => {
        if (neuSet.has(cap.iso3)) return null;
        const isA = sideASet.has(cap.iso3);
        const distKm = Math.round(geoDistKm(cap.lat, cap.lon, p.theaterLat, p.theaterLon));
        if (distKm < 60) return null;
        const lsg = p.coalition?.lsgByIso3[cap.iso3];
        const segs = greatCircleSegments(cap.lat, cap.lon, p.theaterLat, p.theaterLon, 26);
        const midSeg = segs[0] ?? [];
        const midPt = midSeg[Math.floor(midSeg.length * 0.45)];
        const [mx, my] = midPt ? p.proj(midPt[0], midPt[1]) : [0, 0];
        const color = isA ? "#38bdf8" : "#fb7185";
        return (
          <g key={`arc-${cap.iso3}`} pointerEvents="none">
            {segs.map((seg, si) => (
              <polyline
                key={si}
                fill="none"
                points={seg.map(([la, lo]) => p.proj(la, lo).join(",")).join(" ")}
                stroke={color}
                strokeOpacity={0.72}
                strokeWidth={p.coalition?.isPeriphery ? 2.1 : 1.6}
                strokeDasharray={p.coalition?.isPeriphery ? "7 4" : "3 4"}
              />
            ))}
            {midPt && mx > 24 && mx < p.width - 24 && my > 24 && my < p.height - 24 && (
              <text x={mx} y={my - 4} textAnchor="middle" className="wg-arc-lbl">
                [{isA ? "A" : "B"}] {cap.iso3} {distKm.toLocaleString()}km{lsg !== undefined ? ` | LSG ${Math.round(lsg * 100)}%` : ""}
              </text>
            )}
          </g>
        );
      })}

      {p.overlays.chokepoints && STRATEGIC_CHOKEPOINTS.map((ck) => {
        const [cx, cy] = p.proj(ck.lat, ck.lon);
        if (cx < -30 || cx > p.width + 30 || cy < -30 || cy > p.height + 30) return null;
        return (
          <g key={ck.id} transform={`translate(${cx},${cy})`} pointerEvents="none">
            <circle r={6.5} fill="rgba(12, 24, 38, 0.85)" stroke={ck.kind === "NAVAL" ? "#22d3ee" : "#f59e0b"} strokeWidth={1.5} strokeDasharray="2 2" />
            <circle r={2} fill={ck.kind === "NAVAL" ? "#22d3ee" : "#f59e0b"} />
            {p.zoom >= 3 && <text y={14} textAnchor="middle" className="wg-chk-lbl">[CHK] {ck.name}</text>}
          </g>
        );
      })}

      {p.overlays.sovereigntyBorders && activeCapitals.map((cap) => {
        const [px, py] = p.proj(cap.lat, cap.lon);
        if (px < -30 || px > p.width + 30 || py < -30 || py > p.height + 30) return null;
        const tag = sideASet.has(cap.iso3) ? "SIDE A" : sideBSet.has(cap.iso3) ? "SIDE B" : "NEUTRAL";
        const col = tag === "SIDE A" ? "#60a5fa" : tag === "SIDE B" ? "#f87171" : "#fbbf24";
        return (
          <g key={`cap-${cap.iso3}`} transform={`translate(${px},${py})`} pointerEvents="none">
            <circle r={5.5} fill="#07111d" stroke={col} strokeWidth={2} />
            <circle r={2} fill={col} />
            <text y={-8} textAnchor="middle" className="wg-cap-lbl">[{tag}] {cap.iso3}</text>
          </g>
        );
      })}

      {p.measureStart && p.measureEnd && (() => {
        const segs = greatCircleSegments(p.measureStart.lat, p.measureStart.lon, p.measureEnd.lat, p.measureEnd.lon, 24);
        const [sx, sy] = p.proj(p.measureStart.lat, p.measureStart.lon);
        const [ex, ey] = p.proj(p.measureEnd.lat, p.measureEnd.lon);
        const dKm = geoDistKm(p.measureStart.lat, p.measureStart.lon, p.measureEnd.lat, p.measureEnd.lon);
        const brg = initialBearingDeg(p.measureStart.lat, p.measureStart.lon, p.measureEnd.lat, p.measureEnd.lon);
        return (
          <g pointerEvents="none">
            {segs.map((s, idx) => (
              <polyline key={idx} fill="none" points={s.map(([la, lo]) => p.proj(la, lo).join(",")).join(" ")} stroke="#fde047" strokeWidth={2.3} strokeDasharray="6 3" />
            ))}
            <circle cx={sx} cy={sy} r={5} fill="#09131e" stroke="#fde047" strokeWidth={2} />
            <circle cx={ex} cy={ey} r={5} fill="#fde047" stroke="#09131e" strokeWidth={1.5} />
            <text x={(sx + ex) / 2} y={(sy + ey) / 2 - 8} textAnchor="middle" className="wg-ruler-lbl">
              {dKm.toFixed(1)} km ({(dKm / 1.852).toFixed(1)} nm) | BRG {brg.toFixed(1)} deg
            </text>
          </g>
        );
      })()}
    </g>
  );
}
