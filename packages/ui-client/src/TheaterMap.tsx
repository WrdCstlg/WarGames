import React from "react";
import type { GeoCoordWgs84Dto, ScaleTierName } from "@polemos/schemas";
import { renderSidc2525eSvg } from "@polemos/symbology-msdl";
import type { SessionRoleName, SessionStatusSnapshot } from "./GatewayClient.js";
import type { OrderOverlayVector } from "./cbmlValidation.js";
import { getVisibleRosterForRole, type TacticalTrackEntry } from "./tacticalRoster.js";

const W = 860;
const H = 260;
const PAD = 26;

function proj(c: GeoCoordWgs84Dto): readonly [number, number] {
  const x = PAD + ((c.lon_deg - 18.6) / 4.7) * (W - PAD * 2);
  const y = H - PAD - ((c.lat_deg - 54.0) / 1.65) * (H - PAD * 2);
  return [Math.max(PAD, Math.min(W - PAD, x)), Math.max(PAD, Math.min(H - PAD, y))];
}

export interface TheaterMapProps {
  readonly role: SessionRoleName;
  readonly scaleTier: ScaleTierName;
  readonly selectedId: number;
  readonly onSelect: (t: TacticalTrackEntry) => void;
  readonly overlay: OrderOverlayVector | null;
  readonly snap: SessionStatusSnapshot | null;
}

export function TheaterMap(props: TheaterMapProps): React.JSX.Element {
  const { role, scaleTier, selectedId, onSelect, overlay, snap } = props;
  const tracks = getVisibleRosterForRole(role);
  const byId = new Map(tracks.map((t) => [t.id, t] as const));
  const sel = byId.get(selectedId) ?? tracks[0];
  const sh = overlay ? byId.get(overlay.shooter) : undefined;
  const tg = overlay?.target ? byId.get(overlay.target) : undefined;
  const selPt = sel ? proj(sel.pos) : null;
  const shPt = sh ? proj(sh.pos) : null;
  const tgPt = tg ? proj(tg.pos) : null;
  const wpPt = overlay?.wp ? proj(overlay.wp) : null;

  return (
    <section className="c4-card" aria-labelledby="cop-h">
      <div className="c4-split">
        <div>
          <h2 id="cop-h" className="c4-h2">WGS-84 Baltic &amp; Suwalki Tactical COP</h2>
          <div className="c4-sub">Click any 2525E track to synchronize C-BML maneuver or salvo vectors</div>
        </div>
        <div className="c4-kv c4-mt0">
          <span className="c4-badge c4-badge-ok">SHA-256: {snap ? `${snap.sha.slice(0, 12)}..` : "offline"}</span>
          <span className={role === "WhiteCellAdjudicator" ? "c4-badge c4-badge-warn" : "c4-badge c4-badge-ok"}>
            {snap?.truth != null ? `Truth: ${snap.truth} Units` : "SL-13: Truth Omitted"}
          </span>
        </div>
      </div>

      <svg viewBox={`0 0 ${W} ${H}`} className="c4-map-svg" role="img" aria-label="Suwalki Tactical COP">
        <rect width={W} height={H} fill="#08111c" rx={5} />
        <polygon points={`0,0 410,0 325,112 195,188 0,${H}`} fill="#0b1d30" />
        {[19, 20, 21, 22, 23].map((lon) => {
          const [x] = proj({ lat_deg: 54, lon_deg: lon, alt_m: 0 });
          return (
            <g key={lon}>
              <line x1={x} y1={12} x2={x} y2={H - 16} stroke="#16273a" />
              <text x={x + 3} y={H - 5} className="c4-glbl">{lon}E</text>
            </g>
          );
        })}
        {[54.2, 54.7, 55.2].map((lat) => {
          const [, y] = proj({ lat_deg: lat, lon_deg: 18.6, alt_m: 0 });
          return (
            <g key={lat}>
              <line x1={14} y1={y} x2={W - 14} y2={y} stroke="#16273a" />
              <text x={5} y={y - 3} className="c4-glbl">{lat}N</text>
            </g>
          );
        })}
        <text x={38} y={36} className="c4-sec">BALTIC SEA</text>
        <text x={W - 175} y={H - 22} className="c4-sec">SUWALKI CORRIDOR</text>

        {selPt && (
          <circle
            cx={selPt[0]} cy={selPt[1]}
            r={scaleTier === "Tactical" ? 34 : scaleTier === "Operational" ? 52 : 76}
            fill="rgba(76,163,230,0.08)" stroke="#3d82bd" className="c4-dash"
          />
        )}
        {overlay?.kind === "MoveOrder" && shPt && wpPt && (
          <g>
            <line x1={shPt[0]} y1={shPt[1]} x2={wpPt[0]} y2={wpPt[1]} stroke="#52d1ff" strokeWidth={2} className="c4-dash" />
            <circle cx={wpPt[0]} cy={wpPt[1]} r={4.5} fill="#52d1ff" />
          </g>
        )}
        {overlay?.kind === "EngageOrder" && shPt && tgPt && (
          <line x1={shPt[0]} y1={shPt[1]} x2={tgPt[0]} y2={tgPt[1]} stroke="#ff6b7a" strokeWidth={2.2} className="c4-dash" />
        )}

        {tracks.map((t) => {
          const [x, y] = proj(t.pos);
          const active = t.id === selectedId;
          const cepR = Math.min(26, Math.max(4, t.cep / 35));
          const href = `data:image/svg+xml;utf8,${encodeURIComponent(renderSidc2525eSvg(t.sidc, scaleTier))}`;
          return (
            <g key={t.id} className="c4-ptr" onClick={() => onSelect(t)}>
              {t.sensor && (
                <ellipse cx={x} cy={y} rx={cepR} ry={cepR * 0.65} fill="rgba(255,196,86,0.1)" stroke="#e3a83b" className="c4-dash" />
              )}
              {active && <circle cx={x} cy={y} r={18} fill="none" stroke="#7ee7b8" strokeWidth={2} />}
              <image href={href} x={x - 14} y={y - 14} width={28} height={28} />
              <text x={x + 16} y={y + 4} fill={active ? "#fff" : "#bfd4ea"} fontSize={10}>
                #{t.id} {t.callsign.split(" ")[0]}
              </text>
            </g>
          );
        })}
      </svg>
    </section>
  );
}
