import React from "react";
import { CampaignResultsBoard } from "./CampaignResultsBoard.js";
import { fmtPct, type CampaignResultsSummary } from "./campaignResultsModel.js";
import type { CoalitionRunRecordDto } from "./coalitionApi.js";
import type { MapCoalitionContext } from "./mapCatalog.js";
import { WorldMapViewport } from "./WorldMapViewport.js";
import {
  roleFaction, sidcDataUri, type BasemapStyle, type CatalogResponseData, type CopResponseData,
  type CopUnitDto, type LandPoly, type MapMode, type PlwsFrameSummary, type SessionRoleName,
} from "./wargameClient.js";

export type UnfoldPhase = "STANDBY" | "DEPLOYED_T0" | "UNFOLDING_LIVE" | "PAUSED" | "HORIZON_COMPLETE";

export interface CommandLaunchAndMapDeckProps {
  readonly role: SessionRoleName; readonly hasLaunchedInSession: boolean; readonly stageTab: "MAP" | "RESULTS";
  readonly standbyNotice?: string; readonly launchBlockedReason: string | null;
  readonly run: CoalitionRunRecordDto | null; readonly resultsSummary: CampaignResultsSummary | null;
  readonly cop: CopResponseData | null; readonly catalog: CatalogResponseData | null; readonly landPolys: readonly LandPoly[];
  readonly coalition?: MapCoalitionContext; readonly plws: PlwsFrameSummary | null; readonly busy: boolean;
  readonly unfoldPhase: UnfoldPhase; readonly horizonTicks: number; readonly speed: number; readonly aiOpfor: boolean;
  readonly basemap: BasemapStyle; readonly mapMode: MapMode;
  readonly selectedUnitId: number | null; readonly selectedTrackId: number | null;
  readonly selectedSku: string; readonly salvoCount: number; readonly deployTplId: string; readonly auditMsg: string;
  readonly onStageTabChange: (tab: "MAP" | "RESULTS") => void;
  readonly onLaunchAndUnfold: () => void; readonly onFastForward: () => void;
  readonly onTogglePlayPause: () => void; readonly onStepOneTick: () => void;
  readonly onSpeedChange: (spd: number) => void; readonly onToggleAiOpfor: () => void;
  readonly onBasemapChange: (bm: BasemapStyle) => void; readonly onModeChange: (m: MapMode) => void;
  readonly onSelectUnit: (id: number) => void; readonly onSelectTrack: (id: number) => void;
  readonly onSkuChange: (sku: string) => void; readonly onSalvoChange: (n: number) => void; readonly onDeployTplChange: (tpl: string) => void;
  readonly onFireSalvo: () => void; readonly onTestWmdGate: () => void;
  readonly onMapAction: (lat: number, lon: number) => void;
  readonly onOpenRdmModal: () => void; readonly onExportAar: () => void;
}

export function CommandLaunchAndMapDeck(p: CommandLaunchAndMapDeckProps): React.JSX.Element {
  const units = p.cop?.truth_units ?? p.cop?.own_units ?? [];
  const selUnit: CopUnitDto | null = units.find((u) => u.entity_id === p.selectedUnitId) ?? null;
  const tick = p.hasLaunchedInSession ? (p.cop?.tick_index ?? 0) : 0;
  const progressPct = p.hasLaunchedInSession ? Math.min(100, Math.round((tick / Math.max(1, p.horizonTicks)) * 100)) : 0;
  const wpnRangeKm = (p.catalog?.weapons.find((w) => w.sku === p.selectedSku)?.max_range_m ?? 0) / 1000;
  const fac = roleFaction(p.role);
  const reserves = (p.catalog?.reserves ?? []).filter((r) => fac === 0 || r.faction_id === fac);

  const blueUnits = units.filter((u) => u.faction_id === 1);
  const redUnits = units.filter((u) => u.faction_id === 2);
  const blueHulls = blueUnits.reduce((a, u) => a + u.hull_count, 0);
  const redHulls = redUnits.reduce((a, u) => a + u.hull_count, 0);
  const blueLost = blueUnits.reduce((a, u) => a + Math.max(0, u.initial_hulls - u.hull_count), 0);
  const redLost = redUnits.reduce((a, u) => a + Math.max(0, u.initial_hulls - u.hull_count), 0);
  const isPlaying = p.unfoldPhase === "UNFOLDING_LIVE" && p.hasLaunchedInSession;
  const launchDisabled = p.busy || p.role === "GreenNeutral" || p.launchBlockedReason !== null;

  const resBadge = p.resultsSummary
    ? (p.resultsSummary.sideAVictoryProb >= p.resultsSummary.sideBVictoryProb
        ? ` (Side A ${fmtPct(p.resultsSummary.sideAVictoryProb)})`
        : ` (Side B ${fmtPct(p.resultsSummary.sideBVictoryProb)})`)
    : "";

  return (
    <section className="wg-cmd-stage" aria-label="Simulation launch transport, operational map, and results">
      <div className="wg-launch-deck">
        <div className="wg-launch-top">
          <div className="wg-controls">
            <button type="button" className="wg-btn wg-btn-launch-hero" disabled={launchDisabled} onClick={p.onLaunchAndUnfold}>
              {p.busy ? "Deploying coalitions..." : "Launch simulation"}
            </button>
            <button
              type="button" className="wg-btn wg-btn-pri" disabled={launchDisabled} onClick={p.onFastForward}
              title="Fast-forward campaign horizon and open the full victory odds & losses report"
            >
              Fast-forward ({p.horizonTicks} ticks)
            </button>
            {p.launchBlockedReason && <span className="wg-launch-reason" role="status">{p.launchBlockedReason}</span>}
            {p.hasLaunchedInSession && (
              <>
                <div className="wg-stage-tabs" role="group" aria-label="Center stage view">
                  <button type="button" aria-pressed={p.stageTab === "MAP"} className={p.stageTab === "MAP" ? "wg-stage-tab wg-stage-tab-on" : "wg-stage-tab"} onClick={() => p.onStageTabChange("MAP")}>
                    Operational map
                  </button>
                  <button type="button" aria-pressed={p.stageTab === "RESULTS"} className={p.stageTab === "RESULTS" ? "wg-stage-tab wg-stage-tab-on" : "wg-stage-tab wg-stage-tab-cta"} onClick={() => p.onStageTabChange("RESULTS")}>
                    Results &amp; losses{resBadge}
                  </button>
                </div>
                {p.stageTab === "MAP" && (
                  <>
                    <button type="button" className={isPlaying ? "wg-btn wg-btn-warn" : "wg-btn"} disabled={p.role === "GreenNeutral"} onClick={p.onTogglePlayPause}>
                      {isPlaying ? "Pause" : "Play / Resume"}
                    </button>
                    <button type="button" className="wg-btn" disabled={p.role === "GreenNeutral"} onClick={p.onStepOneTick}>
                      Step +1 (+30s)
                    </button>
                  </>
                )}
              </>
            )}
          </div>

          <div className="wg-controls">
            <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Simulation Playback Speed">
              {[1, 2, 4].map((spd) => (
                <button key={spd} type="button" aria-pressed={p.speed === spd} className={p.speed === spd ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onSpeedChange(spd)}>
                  {spd}x
                </button>
              ))}
            </div>
            <button type="button" aria-pressed={p.aiOpfor} className={p.aiOpfor ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={p.onToggleAiOpfor}>
              AI doctrine: {p.aiOpfor ? "On" : "Off"}
            </button>
            <span className={isPlaying ? "wg-pill-live wg-mono" : "wg-clock wg-mono"}>
              {p.hasLaunchedInSession ? p.unfoldPhase.replace(/_/g, " ") : "READY TO LAUNCH"}
            </span>
          </div>
        </div>

        {p.hasLaunchedInSession && (
          <div className="wg-unfold-timeline">
            <div className="wg-kv">
              <span>
                <strong>Tick <code className="wg-mono">{tick} / {p.horizonTicks}</code></strong> (T + {(tick * 0.5).toFixed(1)} min) --{" "}
                <strong style={{ color: "#7dd3fc" }}>Side A: {blueHulls} surviving (-{blueLost} lost)</strong>{" "}
                {p.role === "WhiteCellAdjudicator" ? (
                  <>| <strong style={{ color: "#fca5a5" }}>Side B: {redHulls} surviving (-{redLost} lost)</strong></>
                ) : (
                  <>| <strong>Sensor tracks: {p.cop?.sensor_tracks.length ?? 0}</strong></>
                )}
              </span>
              <span className="wg-controls">
                <span className="wg-muted" title={p.plws ? `Wire telemetry: PLWS ${p.plws.bytes}B (${p.plws.mode})` : undefined}>
                  Total losses: {p.cop?.own_losses ?? 0} | Kills: {p.cop?.confirmed_enemy_kills ?? 0}
                </span>
                {p.stageTab === "MAP" && p.unfoldPhase === "HORIZON_COMPLETE" && (
                  <button type="button" className="wg-btn-xs wg-chip-on" onClick={() => p.onStageTabChange("RESULTS")}>
                    Horizon complete -- View full results &amp; losses
                  </button>
                )}
              </span>
            </div>
            <div className="wg-unfold-bar" aria-label="Simulation Unfolding Progress">
              <div className="wg-unfold-fill" style={{ width: `${progressPct}%` }} />
            </div>
          </div>
        )}
      </div>

      {p.stageTab === "RESULTS" && p.hasLaunchedInSession ? (
        <CampaignResultsBoard
          run={p.run} summary={p.resultsSummary} currentTick={tick}
          confirmedKills={p.cop?.confirmed_enemy_kills ?? 0}
          onSwitchToMap={() => p.onStageTabChange("MAP")}
          onOpenRdmModal={p.onOpenRdmModal} onExportAar={p.onExportAar}
        />
      ) : (
        <>
          <div className="wg-cmd-map-wrap">
            <WorldMapViewport
              cop={p.cop} landPolys={p.landPolys}
              {...(p.coalition ? { coalition: p.coalition } : {})}
              {...(p.standbyNotice ? { standbyNotice: p.standbyNotice } : {})}
              selectedUnitId={p.selectedUnitId} selectedTrackId={p.selectedTrackId}
              weaponRangeKm={wpnRangeKm} mapMode={p.mapMode} basemap={p.basemap}
              onBasemapChange={p.onBasemapChange} onSelectUnit={p.onSelectUnit}
              onSelectTrack={p.onSelectTrack} onMapAction={p.onMapAction}
            />
          </div>

          {p.hasLaunchedInSession && (
            <>
              <div className="wg-cmd-c2-bar">
                <div className="wg-controls">
                  <span className="wg-tag">
                    {selUnit ? `[Side ${selUnit.faction_id === 1 ? "A" : "B"}] ${selUnit.callsign} (${selUnit.hull_count}/${selUnit.initial_hulls} hulls)` : "Click unit on map"}
                  </span>
                  <button type="button" aria-pressed={p.mapMode === "MOVE"} className={p.mapMode === "MOVE" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={!selUnit || p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "MOVE" ? "SELECT" : "MOVE")}>
                    {p.mapMode === "MOVE" ? "Click map destination..." : "Maneuver unit"}
                  </button>
                  <select aria-label="Conventional Weapon SKU" className="wg-select-sm" value={p.selectedSku} onChange={(e) => p.onSkuChange(e.target.value)}>
                    {(p.catalog?.weapons ?? []).map((w) => <option key={w.sku} value={w.sku}>{w.name} ({Math.round(w.max_range_m / 1000)}km)</option>)}
                  </select>
                  <input aria-label="Salvo Rounds" type="number" min={1} max={24} style={{ width: 52 }} className="wg-select-sm wg-mono" value={p.salvoCount} onChange={(e) => p.onSalvoChange(Number(e.target.value) || 2)} />
                  <button type="button" className="wg-btn-xs wg-btn-fire" disabled={!selUnit || !p.selectedTrackId || p.role === "GreenNeutral"} onClick={p.onFireSalvo}>
                    Fire salvo
                  </button>
                  <select aria-label="Reserve Template" className="wg-select-sm" value={p.deployTplId} onChange={(e) => p.onDeployTplChange(e.target.value)}>
                    {reserves.map((r) => <option key={r.template_id} value={r.template_id}>{r.platform}</option>)}
                  </select>
                  <button type="button" aria-pressed={p.mapMode === "DEPLOY"} className={p.mapMode === "DEPLOY" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "DEPLOY" ? "SELECT" : "DEPLOY")}>
                    {p.mapMode === "DEPLOY" ? "Click map to deploy..." : "+ Reserve"}
                  </button>
                  <button type="button" className="wg-btn-xs" disabled={!selUnit} onClick={p.onTestWmdGate} title="Verify Ring 1A NoWmdInvariant blocks nuclear warheads">
                    Verify no-WMD gate
                  </button>
                </div>
                {p.auditMsg && <span className="wg-pill-ok">{p.auditMsg}</span>}
              </div>

              <div className="wg-cmd-bottom-strip">
                <div className="wg-orbat-inline" aria-label="Deployed Formations">
                  {units.slice(0, 14).map((u) => (
                    <button key={u.entity_id} type="button" aria-pressed={u.entity_id === p.selectedUnitId} className={u.entity_id === p.selectedUnitId ? "wg-unit-chip wg-unit-chip-on" : "wg-unit-chip"} onClick={() => p.onSelectUnit(u.entity_id)}>
                      <img src={sidcDataUri(u.sidc_2525e)} alt="" className="wg-sidc-xs" />
                      <span>[{u.faction_id === 1 ? "A" : "B"}] {u.callsign} ({u.hull_count})</span>
                    </button>
                  ))}
                  {(p.cop?.sensor_tracks ?? []).slice(0, 6).map((t) => (
                    <button key={t.track_id} type="button" aria-pressed={t.track_id === p.selectedTrackId} className={t.track_id === p.selectedTrackId ? "wg-trk-chip wg-unit-chip-on" : "wg-trk-chip"} onClick={() => p.onSelectTrack(t.track_id)}>
                      TGT #{t.track_id} ({Math.round(t.cep_m)}m)
                    </button>
                  ))}
                </div>
                <div className="wg-bda-ticker" role="log" aria-label="Live battle damage and salvo log">
                  {(p.cop?.bda_feed ?? []).length === 0 ? (
                    <span className="wg-muted">Salvo &amp; battle-damage log: waiting for engagements...</span>
                  ) : (
                    (p.cop?.bda_feed ?? []).slice(0, 4).map((b, i) => (
                      <span key={`${b.tick}-${i}`} className="wg-bda-pill">
                        <strong>[T{b.tick}]</strong> {b.shooter_callsign} -&gt; {b.target_callsign} ({b.munition_sku}, {b.kills} kills)
                      </span>
                    ))
                  )}
                </div>
              </div>
            </>
          )}
        </>
      )}
    </section>
  );
}
