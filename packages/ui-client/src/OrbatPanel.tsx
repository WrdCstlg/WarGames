import React, { useState } from "react";
import type { CopResponseData, CopUnitDto, MapMode, ReserveUnitTemplateDto, SessionRoleName } from "./wargameClient.js";
import { roleFaction, sidcDataUri } from "./wargameClient.js";

type Tab = "ALL" | "AIR" | "NAVY" | "GND" | "RADAR";
const GND_SET = new Set(["Infantry", "Armor", "Artillery", "AirDefense", "Logistics"]);

export interface OrbatPanelProps {
  readonly cop: CopResponseData | null;
  readonly role: SessionRoleName;
  readonly reserves: readonly ReserveUnitTemplateDto[];
  readonly selectedUnitId: number | null;
  readonly selectedTrackId: number | null;
  readonly deployTplId: string;
  readonly mapMode: MapMode;
  readonly onSelectUnit: (id: number) => void;
  readonly onSelectTrack: (id: number) => void;
  readonly onDeployTplChange: (id: string) => void;
  readonly onArmDeployMode: () => void;
}

const match = (u: CopUnitDto, t: Tab): boolean =>
  t === "ALL" || (t === "AIR" && u.branch === "AirForce") || (t === "NAVY" && (u.branch === "Navy" || u.branch === "Subsurface")) || (t === "GND" && GND_SET.has(u.branch));

export function OrbatPanel(p: OrbatPanelProps): React.JSX.Element {
  const [tab, setTab] = useState<Tab>("ALL");
  const active = (p.cop?.truth_units ?? p.cop?.own_units ?? []).filter((u) => u.hull_count > 0);
  const tracks = p.cop?.sensor_tracks ?? [];
  const fac = roleFaction(p.role);
  const res = p.reserves.filter((r) => fac === 0 || r.faction_id === fac);
  const tabs: ReadonlyArray<readonly [Tab, string, number]> = [
    ["ALL", "ALL", active.length],
    ["AIR", "AIR", active.filter((u) => match(u, "AIR")).length],
    ["NAVY", "SEA", active.filter((u) => match(u, "NAVY")).length],
    ["GND", "GND", active.filter((u) => match(u, "GND")).length],
    ["RADAR", "RDR", tracks.length],
  ];

  return (
    <aside className="wg-side wg-side-left" aria-label="Joint ORBAT">
      <div className="wg-sec-hdr"><span>JOINT ORBAT</span><span className="wg-pill">{active.length} UNITS</span></div>
      <div className="wg-tabs">
        {tabs.map(([k, lbl, n]) => (
          <button key={k} type="button" className={tab === k ? "wg-tab wg-tab-on" : "wg-tab"} onClick={() => setTab(k)}>{lbl} ({n})</button>
        ))}
      </div>

      <div className="wg-scroll">
        {tab === "RADAR" ? (
          tracks.length === 0 ? <div className="wg-empty">No hostile tracks detected.</div> : tracks.map((t) => (
            <div key={`${t.track_id}-${t.observer_faction_id}`} className={p.selectedTrackId === t.track_id ? "wg-ucard wg-ucard-sel" : "wg-ucard"} onClick={() => p.onSelectTrack(t.track_id)}>
              <div className="wg-ucard-top"><strong className="wg-red">TRK-{t.track_id}</strong><span className="wg-tag">{Math.round(t.confidence * 100)}%</span></div>
              <div className="wg-muted">{t.lat_deg.toFixed(2)}N, {t.lon_deg.toFixed(2)}E | CEP {Math.round(t.cep_m)}m</div>
            </div>
          ))
        ) : (
          active.filter((u) => match(u, tab)).map((u) => (
            <div key={u.entity_id} className={p.selectedUnitId === u.entity_id ? "wg-ucard wg-ucard-sel" : "wg-ucard"} onClick={() => p.onSelectUnit(u.entity_id)}>
              <div className="wg-ucard-row">
                <img src={sidcDataUri(u.sidc_2525e)} alt="" width={30} height={30} />
                <div className="wg-ucard-body">
                  <div className="wg-ucard-top"><strong>{u.callsign}</strong><span className="wg-tag">{u.branch}</span></div>
                  <div className="wg-muted">{u.platform}</div>
                  <div className="wg-metrics"><span>H:{u.hull_count}/{u.initial_hulls}</span><span>Ammo:{u.munition_rounds}</span><span>{u.pending_waypoints ? "MOV" : "RDY"}</span></div>
                </div>
              </div>
            </div>
          ))
        )}
      </div>

      {p.role !== "GreenNeutral" && res.length > 0 && (
        <div className="wg-box">
          <div className="wg-sec-hdr"><span>REINFORCEMENTS</span><span className="wg-tag">CONV</span></div>
          <select aria-label="Reserve Unit" className="wg-select" value={p.deployTplId} onChange={(e) => p.onDeployTplChange(e.target.value)}>
            {res.map((r) => <option key={r.template_id} value={r.template_id}>[{r.branch}] {r.platform}</option>)}
          </select>
          <button type="button" className={p.mapMode === "DEPLOY" ? "wg-btn wg-btn-warn wg-w100" : "wg-btn wg-btn-pri wg-w100"} onClick={p.onArmDeployMode}>
            {p.mapMode === "DEPLOY" ? "Click Map to Place Reserve..." : "Deploy Reserve on Map"}
          </button>
        </div>
      )}
    </aside>
  );
}
