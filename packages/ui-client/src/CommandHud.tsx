import React, { useState } from "react";
import type { ConventionalWeaponDto, CopResponseData, CopUnitDto, MapMode, PlwsFrameSummary, SessionRoleName } from "./wargameClient.js";
import { geoDistKm } from "./wargameClient.js";

export interface CommandHudProps {
  readonly cop: CopResponseData | null;
  readonly role: SessionRoleName;
  readonly weapons: readonly ConventionalWeaponDto[];
  readonly selectedUnit: CopUnitDto | null;
  readonly selectedTrackId: number | null;
  readonly selectedSku: string;
  readonly salvoCount: number;
  readonly mapMode: MapMode;
  readonly plws: PlwsFrameSummary | null;
  readonly auditMsg: string;
  readonly onSkuChange: (sku: string) => void;
  readonly onSalvoChange: (n: number) => void;
  readonly onSelectTrack: (id: number) => void;
  readonly onModeChange: (m: MapMode) => void;
  readonly onFireSalvo: () => void;
  readonly onTestWmdGate: () => void;
}

export function CommandHud(p: CommandHudProps): React.JSX.Element {
  const [auditOpen, setAuditOpen] = useState(false);
  const tracks = p.cop?.sensor_tracks ?? [];
  const u = p.selectedUnit;
  const enemyTruth = p.role === "WhiteCellAdjudicator" && u
    ? (p.cop?.truth_units ?? []).filter((e) => e.faction_id !== u.faction_id && e.hull_count > 0 && e.faction_id !== 3)
    : [];
  const wpn = p.weapons.find((w) => w.sku === p.selectedSku) ?? p.weapons[0] ?? null;
  const maxKm = wpn ? wpn.max_range_m / 1000 : 0;

  const trk = tracks.find((t) => t.track_id === p.selectedTrackId);
  const etr = enemyTruth.find((e) => e.entity_id === p.selectedTrackId);
  const tgt = trk
    ? { id: trk.track_id, lbl: `TRK-${trk.track_id}`, lat: trk.lat_deg, lon: trk.lon_deg }
    : etr
      ? { id: etr.entity_id, lbl: etr.callsign, lat: etr.lat_deg, lon: etr.lon_deg }
      : null;

  const dist = u && tgt ? geoDistKm(u.lat_deg, u.lon_deg, tgt.lat, tgt.lon) : null;
  const okRng = dist !== null && dist <= maxKm;
  const skus = u ? p.weapons.filter((w) => w.sku === u.primary_sku || w.sku === u.secondary_sku) : [];

  return (
    <aside className="wg-side wg-side-right" aria-label="Tactical Command">
      <div className="wg-sec-hdr"><span>TACTICAL C2 &amp; FIRES</span><span className="wg-pill-ok">NO WMD</span></div>

      {u ? (
        <div className="wg-box">
          <div className="wg-ucard-top"><strong>{u.callsign}</strong><span className="wg-tag">{u.domain}</span></div>
          <div className="wg-muted">{u.platform}</div>
          <div className="wg-metrics"><span>{u.lat_deg.toFixed(2)}N,{u.lon_deg.toFixed(2)}E</span><span>Alt:{Math.round(u.alt_m)}m</span><span>Rdr:{u.sensor_range_km}km</span></div>
          <div className="wg-metrics"><span>Hulls:{u.hull_count}/{u.initial_hulls}</span><span>Ammo:{u.munition_rounds}</span><span>Fuel:{Math.round(u.fuel_kg / 1000)}t</span></div>
          {p.role !== "GreenNeutral" && (
            <div className="wg-mode-row">
              <button type="button" className={p.mapMode === "SELECT" ? "wg-btn wg-btn-pri" : "wg-btn"} onClick={() => p.onModeChange("SELECT")}>Inspect</button>
              <button type="button" className={p.mapMode === "MOVE" ? "wg-btn wg-btn-warn" : "wg-btn"} onClick={() => p.onModeChange("MOVE")}>Maneuver</button>
            </div>
          )}
        </div>
      ) : (
        <div className="wg-empty">Select a unit to command.</div>
      )}

      {u && p.role !== "GreenNeutral" && u.munition_rounds > 0 && (
        <div className="wg-box">
          <div className="wg-sec-hdr"><span>CONVENTIONAL FIRES</span><span className="wg-tag">{maxKm.toFixed(0)}KM</span></div>
          <select aria-label="Weapon" className="wg-select" value={wpn?.sku ?? ""} onChange={(e) => p.onSkuChange(e.target.value)}>
            {(skus.length ? skus : p.weapons).map((w) => (
              <option key={w.sku} value={w.sku}>{w.name} ({Math.round(w.max_range_m / 1000)}km)</option>
            ))}
          </select>
          <label className="wg-lbl">
            Target Contact:
            <select className="wg-select" value={p.selectedTrackId ?? ""} onChange={(e) => p.onSelectTrack(Number(e.target.value))}>
              <option value="">-- Select Target --</option>
              {tracks.map((t) => <option key={`t-${t.track_id}`} value={t.track_id}>TRK-{t.track_id} ({geoDistKm(u.lat_deg, u.lon_deg, t.lat_deg, t.lon_deg).toFixed(0)}km)</option>)}
              {enemyTruth.map((e) => <option key={`e-${e.entity_id}`} value={e.entity_id}>{e.callsign} ({geoDistKm(u.lat_deg, u.lon_deg, e.lat_deg, e.lon_deg).toFixed(0)}km)</option>)}
            </select>
          </label>
          <label className="wg-lbl">
            Salvo: <strong>{p.salvoCount}</strong> rds
            <input type="range" min={1} max={Math.min(24, Math.max(1, u.munition_rounds))} value={p.salvoCount} onChange={(e) => p.onSalvoChange(Number(e.target.value))} />
          </label>
          {dist !== null && (
            <div className={okRng ? "wg-range-ok" : "wg-range-out"}>
              {tgt?.lbl}: {dist.toFixed(1)} / {maxKm.toFixed(0)} km ({okRng ? "IN RANGE" : "OUT OF RANGE"})
            </div>
          )}
          <button type="button" className="wg-btn wg-btn-fire wg-w100" disabled={!tgt || !okRng} onClick={p.onFireSalvo}>
            LAUNCH CONVENTIONAL SALVO
          </button>
        </div>
      )}

      <div className="wg-box wg-grow">
        <div className="wg-sec-hdr"><span>COMBAT BDA</span><span className="wg-tag">K:{p.cop?.confirmed_enemy_kills ?? 0} L:{p.cop?.own_losses ?? 0}</span></div>
        <div className="wg-bda-list">
          {(p.cop?.bda_feed ?? []).length === 0 ? <div className="wg-muted">No salvos adjudicated yet.</div> : (p.cop?.bda_feed ?? []).slice(0, 12).map((b, i) => (
            <div key={`${b.tick}-${i}`} className="wg-bda-row">
              <strong>[T+{b.tick}]</strong> {b.shooter_callsign}-&gt;{b.target_callsign} ({b.range_km}km): <span className={b.kills ? "wg-red" : "wg-muted"}>{b.kills} kills</span>
            </div>
          ))}
        </div>
      </div>

      <div className="wg-box">
        <button type="button" className="wg-btn wg-w100" onClick={() => setAuditOpen((v) => !v)}>{auditOpen ? "Hide" : "Show"} No-WMD &amp; SL-13 Audit</button>
        {auditOpen && (
          <div className="wg-audit">
            <div>{p.cop?.filter_mode ?? "n/a"} | PLWS: {p.plws ? `${p.plws.magic} (${p.plws.bytes}B, SL13:${p.plws.sl13Ok ? "OK" : "ERR"})` : "wait"}</div>
            <div>SHA: {(p.cop?.state_sha256_hex ?? "").slice(0, 18)}...</div>
            <button type="button" className="wg-btn wg-btn-warn wg-w100" onClick={p.onTestWmdGate}>Test WMD Gate (B61-12 -&gt; 422)</button>
            {p.auditMsg && <div className="wg-audit-res">{p.auditMsg}</div>}
          </div>
        )}
      </div>
    </aside>
  );
}
