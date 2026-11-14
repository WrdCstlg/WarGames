import React from "react";
import type { MapCoalitionContext } from "./mapCatalog.js";
import { WorldMapViewport } from "./WorldMapViewport.js";
import {
  roleFaction,
  sidcDataUri,
  type BasemapStyle,
  type CatalogResponseData,
  type CopResponseData,
  type CopUnitDto,
  type LandPoly,
  type MapMode,
  type PlwsFrameSummary,
  type SessionRoleName,
} from "./wargameClient.js";

export type UnfoldPhase = "STANDBY" | "DEPLOYED_T0" | "UNFOLDING_LIVE" | "PAUSED" | "HORIZON_COMPLETE";

export interface CommandLaunchAndMapDeckProps {
  readonly role: SessionRoleName;
  readonly cop: CopResponseData | null;
  readonly catalog: CatalogResponseData | null;
  readonly landPolys: readonly LandPoly[];
  readonly coalition?: MapCoalitionContext;
  readonly plws: PlwsFrameSummary | null;
  readonly busy: boolean;
  readonly unfoldPhase: UnfoldPhase;
  readonly horizonTicks: number;
  readonly speed: number;
  readonly aiOpfor: boolean;
  readonly basemap: BasemapStyle;
  readonly mapMode: MapMode;
  readonly selectedUnitId: number | null;
  readonly selectedTrackId: number | null;
  readonly selectedSku: string;
  readonly salvoCount: number;
  readonly deployTplId: string;
  readonly auditMsg: string;
  readonly onLaunchAndUnfold: () => void;
  readonly onFastForward: () => void;
  readonly onTogglePlayPause: () => void;
  readonly onStepOneTick: () => void;
  readonly onSpeedChange: (spd: number) => void;
  readonly onToggleAiOpfor: () => void;
  readonly onBasemapChange: (bm: BasemapStyle) => void;
  readonly onModeChange: (m: MapMode) => void;
  readonly onSelectUnit: (id: number) => void;
  readonly onSelectTrack: (id: number) => void;
  readonly onSkuChange: (sku: string) => void;
  readonly onSalvoChange: (n: number) => void;
  readonly onDeployTplChange: (tpl: string) => void;
  readonly onFireSalvo: () => void;
  readonly onTestWmdGate: () => void;
  readonly onMapAction: (lat: number, lon: number) => void;
}

export function CommandLaunchAndMapDeck(p: CommandLaunchAndMapDeckProps): React.JSX.Element {
  const units = p.cop?.truth_units ?? p.cop?.own_units ?? [];
  const selUnit: CopUnitDto | null = units.find((u) => u.entity_id === p.selectedUnitId) ?? null;
  const tick = p.cop?.tick_index ?? 0;
  const progressPct = Math.min(100, Math.round((tick / Math.max(1, p.horizonTicks)) * 100));
  const wpnRangeKm = (p.catalog?.weapons.find((w) => w.sku === p.selectedSku)?.max_range_m ?? 0) / 1000;
  const fac = roleFaction(p.role);
  const reserves = (p.catalog?.reserves ?? []).filter((r) => fac === 0 || r.faction_id === fac);

  const blueHulls = units.filter((u) => u.faction_id === 1).reduce((a, u) => a + u.hull_count, 0);
  const redHulls = units.filter((u) => u.faction_id === 2).reduce((a, u) => a + u.hull_count, 0);
  const isPlaying = p.unfoldPhase === "UNFOLDING_LIVE";

  return (
    <section className="wg-cmd-stage" aria-label="Simulation Launch Transport and Live Unfolding Map">
      <div className="wg-launch-deck">
        <div className="wg-launch-top">
          <div className="wg-controls">
            <button
              type="button"
              className="wg-btn wg-btn-launch-hero"
              disabled={p.busy || p.role === "GreenNeutral"}
              onClick={p.onLaunchAndUnfold}
            >
              {p.busy ? "DEPLOYING COALITIONS..." : "LAUNCH & UNFOLD SIMULATION"}
            </button>
            <button
              type="button"
              className="wg-btn wg-btn-pri"
              disabled={p.busy || p.role === "GreenNeutral"}
              onClick={p.onFastForward}
              title="Deploy and fast-forward full campaign horizon + Monte Carlo sweep immediately"
            >
              FAST-FORWARD ({p.horizonTicks}t)
            </button>
            <button
              type="button"
              className={isPlaying ? "wg-btn wg-btn-warn" : "wg-btn"}
              disabled={p.role === "GreenNeutral"}
              onClick={p.onTogglePlayPause}
            >
              {isPlaying ? "PAUSE UNFOLDING" : "PLAY / RESUME"}
            </button>
            <button
              type="button"
              className="wg-btn"
              disabled={p.role === "GreenNeutral"}
              onClick={p.onStepOneTick}
            >
              STEP +1 (+30s)
            </button>
          </div>

          <div className="wg-controls">
            <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Simulation Playback Speed">
              {[1, 2, 4].map((spd) => (
                <button
                  key={spd}
                  type="button"
                  className={p.speed === spd ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"}
                  onClick={() => p.onSpeedChange(spd)}
                >
                  {spd}x
                </button>
              ))}
            </div>
            <button type="button" className={p.aiOpfor ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={p.onToggleAiOpfor}>
              AI DOCTRINE: {p.aiOpfor ? "ON" : "OFF"}
            </button>
            <span className={isPlaying ? "wg-pill-live" : "wg-clock"}>{p.unfoldPhase.replace(/_/g, " ")}</span>
          </div>
        </div>

        <div className="wg-unfold-timeline">
          <div className="wg-kv">
            <span>
              <strong>TIMELINE: TICK {tick} / {p.horizonTicks}</strong> (T + {(tick * 0.5).toFixed(1)} min) --{" "}
              <strong style={{ color: "#7dd3fc" }}>[SIDE A] Active Hulls: {blueHulls}</strong>{" "}
              {p.role === "WhiteCellAdjudicator" ? (
                <>| <strong style={{ color: "#fca5a5" }}>[SIDE B] Active Hulls: {redHulls}</strong></>
              ) : (
                <>| <strong>Sensor Tracks: {p.cop?.sensor_tracks.length ?? 0}</strong></>
              )}
            </span>
            <span className="wg-muted">
              Losses: {p.cop?.own_losses ?? 0} | Confirmed Kills: {p.cop?.confirmed_enemy_kills ?? 0}
              {p.plws ? ` | PLWS ${p.plws.bytes}B (${p.plws.mode})` : ""}
            </span>
          </div>
          <div className="wg-unfold-bar" aria-label="Simulation Unfolding Progress">
            <div className="wg-unfold-fill" style={{ width: `${progressPct}%` }} />
          </div>
        </div>
      </div>

      <div className="wg-cmd-map-wrap">
        <WorldMapViewport
          cop={p.cop}
          landPolys={p.landPolys}
          {...(p.coalition ? { coalition: p.coalition } : {})}
          selectedUnitId={p.selectedUnitId}
          selectedTrackId={p.selectedTrackId}
          weaponRangeKm={wpnRangeKm}
          mapMode={p.mapMode}
          basemap={p.basemap}
          onBasemapChange={p.onBasemapChange}
          onSelectUnit={p.onSelectUnit}
          onSelectTrack={p.onSelectTrack}
          onMapAction={p.onMapAction}
        />
      </div>

      <div className="wg-cmd-c2-bar">
        <div className="wg-controls">
          <span className="wg-tag">
            {selUnit ? `[${selUnit.faction_id === 1 ? "SIDE A" : "SIDE B"}] ${selUnit.callsign} (${selUnit.hull_count}/${selUnit.initial_hulls} hulls)` : "Click unit on map"}
          </span>
          <button type="button" className={p.mapMode === "MOVE" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={!selUnit || p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "MOVE" ? "SELECT" : "MOVE")}>
            {p.mapMode === "MOVE" ? "Click Map Destination..." : "Maneuver Unit"}
          </button>
          <select aria-label="Conventional Weapon SKU" className="wg-select-sm" value={p.selectedSku} onChange={(e) => p.onSkuChange(e.target.value)}>
            {(p.catalog?.weapons ?? []).map((w) => <option key={w.sku} value={w.sku}>{w.name} ({Math.round(w.max_range_m / 1000)}km)</option>)}
          </select>
          <input aria-label="Salvo Rounds" type="number" min={1} max={24} style={{ width: 52 }} className="wg-select-sm" value={p.salvoCount} onChange={(e) => p.onSalvoChange(Number(e.target.value) || 2)} />
          <button type="button" className="wg-btn-xs wg-btn-fire" disabled={!selUnit || !p.selectedTrackId || p.role === "GreenNeutral"} onClick={p.onFireSalvo}>
            FIRE SALVO
          </button>
          <select aria-label="Reserve Template" className="wg-select-sm" value={p.deployTplId} onChange={(e) => p.onDeployTplChange(e.target.value)}>
            {reserves.map((r) => <option key={r.template_id} value={r.template_id}>{r.platform}</option>)}
          </select>
          <button type="button" className={p.mapMode === "DEPLOY" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "DEPLOY" ? "SELECT" : "DEPLOY")}>
            {p.mapMode === "DEPLOY" ? "Click Map to Deploy..." : "+ Reserve"}
          </button>
          <button type="button" className="wg-btn-xs" disabled={!selUnit} onClick={p.onTestWmdGate} title="Verify Ring 1A NoWmdInvariant blocks nuclear warheads">
            Audit No-WMD
          </button>
        </div>
        {p.auditMsg && <span className="wg-pill-ok">{p.auditMsg}</span>}
      </div>

      <div className="wg-cmd-bottom-strip">
        <div className="wg-orbat-inline" aria-label="Deployed Formations">
          {units.slice(0, 14).map((u) => (
            <button
              key={u.entity_id}
              type="button"
              className={u.entity_id === p.selectedUnitId ? "wg-unit-chip wg-unit-chip-on" : "wg-unit-chip"}
              onClick={() => p.onSelectUnit(u.entity_id)}
            >
              <img src={sidcDataUri(u.sidc_2525e)} alt="" className="wg-sidc-xs" />
              <span>[{u.faction_id === 1 ? "A" : "B"}] {u.callsign} ({u.hull_count})</span>
            </button>
          ))}
          {(p.cop?.sensor_tracks ?? []).slice(0, 6).map((t) => (
            <button
              key={t.track_id}
              type="button"
              className={t.track_id === p.selectedTrackId ? "wg-trk-chip wg-unit-chip-on" : "wg-trk-chip"}
              onClick={() => p.onSelectTrack(t.track_id)}
            >
              TGT #{t.track_id} ({Math.round(t.cep_m)}m)
            </button>
          ))}
        </div>
        <div className="wg-bda-ticker" role="log" aria-label="Live Battle Damage and Salvo Unfolding Log">
          {(p.cop?.bda_feed ?? []).length === 0 ? (
            <span className="wg-muted">Live Salvo &amp; BDA Ticker: Press LAUNCH &amp; UNFOLD SIMULATION to watch maneuvers and salvos unfold tick-by-tick.</span>
          ) : (
            (p.cop?.bda_feed ?? []).slice(0, 4).map((b, i) => (
              <span key={`${b.tick}-${i}`} className="wg-bda-pill">
                <strong>[T{b.tick}]</strong> {b.shooter_callsign} -&gt; {b.target_callsign} ({b.munition_sku}, {b.kills} kills)
              </span>
            ))
          )}
        </div>
      </div>
    </section>
  );
}
