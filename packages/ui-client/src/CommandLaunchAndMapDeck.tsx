import React from "react";
import { CampaignResultsBoard } from "./CampaignResultsBoard.js";
import type { CampaignResultsSummary } from "./campaignResultsModel.js";
import { STEP_DT_PRESETS, type CoaCompareRespDto, type CoalitionRunRecordDto } from "./coalitionApi.js";
import { shortCallsign } from "./commandCenterUtils.js";
import type { MapCoalitionContext } from "./mapCatalog.js";
import { fmtHPlus, plainLabel } from "./staffBriefModel.js";
import { WorldMapViewport } from "./WorldMapViewport.js";
import {
  STEP_SECONDS, roleFaction, sidcDataUri, type BasemapStyle, type CatalogResponseData, type CopResponseData,
  type CopUnitDto, type LandPoly, type MapMode, type PlwsFrameSummary, type SessionRoleName,
} from "./wargameClient.js";

export type UnfoldPhase = "STANDBY" | "DEPLOYED_T0" | "UNFOLDING_LIVE" | "PAUSED" | "HORIZON_COMPLETE";

const PHASE_LABELS: Readonly<Record<UnfoldPhase, string>> = {
  STANDBY: "Ready", DEPLOYED_T0: "Deployed", UNFOLDING_LIVE: "Running", PAUSED: "Paused", HORIZON_COMPLETE: "Window complete",
};

export interface CommandLaunchAndMapDeckProps {
  readonly role: SessionRoleName; readonly hasLaunchedInSession: boolean; readonly stageTab: "MAP" | "RESULTS";
  readonly standbyNotice?: string; readonly launchBlockedReason: string | null;
  readonly run: CoalitionRunRecordDto | null; readonly pinnedRun: CoalitionRunRecordDto | null; readonly coaDiff: CoaCompareRespDto | null;
  readonly resultsSummary: CampaignResultsSummary | null;
  readonly cop: CopResponseData | null; readonly catalog: CatalogResponseData | null; readonly landPolys: readonly LandPoly[];
  readonly coalition?: MapCoalitionContext; readonly plws: PlwsFrameSummary | null; readonly busy: boolean;
  readonly unfoldPhase: UnfoldPhase; readonly horizonTicks: number; readonly speed: number; readonly stepDtS: number; readonly aiOpfor: boolean;
  readonly basemap: BasemapStyle; readonly mapMode: MapMode;
  readonly selectedUnitId: number | null; readonly selectedTrackId: number | null;
  readonly selectedSku: string; readonly salvoCount: number; readonly deployTplId: string; readonly auditMsg: string;
  readonly onStageTabChange: (tab: "MAP" | "RESULTS") => void;
  readonly onLaunchAndUnfold: () => void; readonly onFastForward: () => void;
  readonly onTogglePlayPause: () => void; readonly onStepOneTick: () => void;
  readonly onSpeedChange: (spd: number) => void; readonly onStepDtChange: (dt: number) => void; readonly onToggleAiOpfor: () => void;
  readonly onPinBaseline: () => void; readonly onComparePinned: () => void;
  readonly onBasemapChange: (bm: BasemapStyle) => void; readonly onModeChange: (m: MapMode) => void;
  readonly onSelectUnit: (id: number) => void; readonly onSelectTrack: (id: number) => void;
  readonly onSkuChange: (sku: string) => void; readonly onSalvoChange: (n: number) => void; readonly onDeployTplChange: (tpl: string) => void;
  readonly onFireSalvo: () => void; readonly onTestWmdGate: () => void;
  readonly onMapAction: (lat: number, lon: number) => void;
  readonly onOpenRdmModal: () => void; readonly onExportAar: () => void;
  readonly onOpenGuide: () => void; readonly onToast: (msg: string) => void;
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
  const windowEnd = fmtHPlus(p.horizonTicks * STEP_SECONDS);
  // Elapsed time comes from the gateway; without it show the step count instead of inventing a clock.
  const elapsedS = p.hasLaunchedInSession ? p.cop?.sim_elapsed_seconds : undefined;
  const clock = elapsedS === undefined ? `Step ${tick}` : fmtHPlus(elapsedS);
  // A faction commander only holds counts for their own side; the gateway never sends the other (SL-13).
  const sideStats: readonly (readonly [string, string, number, number])[] = [
    ...(p.role === "RedCommand" ? [] : [["A", "wg-a", blueHulls, blueLost] as const]),
    ...(p.role === "BlueCommand" ? [] : [["B", "wg-b", redHulls, redLost] as const]),
  ];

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
              title="Run the whole engagement window at once and open the commander's summary"
            >
              Fast-forward to {windowEnd}
            </button>
            {p.launchBlockedReason && <span className="wg-launch-reason" role="status">{p.launchBlockedReason}</span>}
            {p.hasLaunchedInSession && (
              <>
                <div className="wg-stage-tabs" role="group" aria-label="Center stage view">
                  <button type="button" aria-pressed={p.stageTab === "MAP"} className={p.stageTab === "MAP" ? "wg-stage-tab wg-stage-tab-on" : "wg-stage-tab"} onClick={() => p.onStageTabChange("MAP")}>
                    Operational map
                  </button>
                  <button type="button" aria-pressed={p.stageTab === "RESULTS"} className={p.stageTab === "RESULTS" ? "wg-stage-tab wg-stage-tab-on" : "wg-stage-tab wg-stage-tab-cta"} onClick={() => p.onStageTabChange("RESULTS")}>
                    Summary and results
                  </button>
                </div>
                {p.stageTab === "MAP" && (
                  <>
                    <button type="button" className={isPlaying ? "wg-btn wg-btn-warn" : "wg-btn"} disabled={p.role === "GreenNeutral"} onClick={p.onTogglePlayPause}>
                      {isPlaying ? "Pause" : "Play / Resume"}
                    </button>
                    <button type="button" className="wg-btn" disabled={p.role === "GreenNeutral"} onClick={p.onStepOneTick}>
                      Advance {STEP_SECONDS / 60} min
                    </button>
                  </>
                )}
              </>
            )}
          </div>

          <div className="wg-controls">
            <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Simulation step size">
              {STEP_DT_PRESETS.map(([dt, lbl]) => (
                <button key={dt} type="button" aria-pressed={p.stepDtS === dt} className={p.stepDtS === dt ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onStepDtChange(dt)}>{lbl}</button>
              ))}
            </div>
            <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Playback speed">
              {[1, 2, 4].map((spd) => (
                <button key={spd} type="button" aria-pressed={p.speed === spd} className={p.speed === spd ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onSpeedChange(spd)}>{spd}x</button>
              ))}
            </div>
            <button
              type="button" aria-pressed={p.aiOpfor} className={p.aiOpfor ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={p.onToggleAiOpfor}
              title="When on, the doctrine planner commands every side you are not playing"
            >
              Automated commanders: {p.aiOpfor ? "On" : "Off"}
            </button>
            <span className={isPlaying ? "wg-pill-live" : "wg-clock"}>
              {p.hasLaunchedInSession ? PHASE_LABELS[p.unfoldPhase] : "Ready to launch"}
            </span>
          </div>
        </div>

        {p.hasLaunchedInSession && (
          <div className="wg-unfold-timeline">
            <div className="wg-kv">
              <span>
                <strong className="wg-mono">{clock}</strong> (window to {elapsedS === undefined ? `step ${p.horizonTicks}` : windowEnd}):{" "}
                {sideStats.map(([side, cls, hulls, lost]) => (
                  <strong key={side} className={cls}> Side {side}: {hulls.toLocaleString()} platforms ({lost.toLocaleString()} lost) </strong>
                ))}
                {p.role !== "WhiteCellAdjudicator" && <strong>| Enemy tracks held: {p.cop?.sensor_tracks.length ?? 0}</strong>}
              </span>
              <span className="wg-controls">
                <span className="wg-muted" title={p.plws ? `Fog-of-war data link: ${p.plws.bytes} bytes (${p.plws.mode})` : undefined}>
                  Platforms lost: {(p.cop?.own_losses ?? 0).toLocaleString()} | Confirmed enemy kills: {(p.cop?.confirmed_enemy_kills ?? 0).toLocaleString()}
                </span>
                {p.stageTab === "MAP" && p.unfoldPhase === "HORIZON_COMPLETE" && (
                  <button type="button" className="wg-btn-xs wg-chip-on" onClick={() => p.onStageTabChange("RESULTS")}>
                    Window complete: view summary and results
                  </button>
                )}
              </span>
            </div>
            <div className="wg-unfold-bar" role="img" aria-label={`Engagement window ${progressPct}% complete`}>
              <div className="wg-unfold-fill" style={{ width: `${progressPct}%` }} />
            </div>
          </div>
        )}
      </div>

      {p.stageTab === "RESULTS" && p.hasLaunchedInSession ? (
        <CampaignResultsBoard
          run={p.run} pinnedRun={p.pinnedRun} coaDiff={p.coaDiff} summary={p.resultsSummary}
          onPinBaseline={p.onPinBaseline} onComparePinned={p.onComparePinned}
          onSwitchToMap={() => p.onStageTabChange("MAP")}
          onOpenRdmModal={p.onOpenRdmModal} onExportAar={p.onExportAar}
          onOpenGuide={p.onOpenGuide} onToast={p.onToast}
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
                    {selUnit
                      ? `Side ${selUnit.faction_id === 1 ? "A" : "B"}: ${selUnit.platform}, ${selUnit.hull_count} of ${selUnit.initial_hulls} platforms${selUnit.tactical_task ? `, task: ${plainLabel(selUnit.tactical_task)}` : ""}`
                      : "Select a formation on the map"}
                  </span>
                  <button type="button" aria-pressed={p.mapMode === "MOVE"} className={p.mapMode === "MOVE" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={!selUnit || p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "MOVE" ? "SELECT" : "MOVE")}>
                    {p.mapMode === "MOVE" ? "Click map destination..." : "Maneuver formation"}
                  </button>
                  <select aria-label="Weapon" className="wg-select-sm" value={p.selectedSku} onChange={(e) => p.onSkuChange(e.target.value)}>
                    {(p.catalog?.weapons ?? []).map((w) => <option key={w.sku} value={w.sku}>{w.name} ({Math.round(w.max_range_m / 1000)}km)</option>)}
                  </select>
                  <input aria-label="Rounds in salvo" type="number" min={1} max={24} style={{ width: 52 }} className="wg-select-sm wg-mono" value={p.salvoCount} onChange={(e) => p.onSalvoChange(Number(e.target.value) || 2)} />
                  <button type="button" className="wg-btn-xs wg-btn-fire" disabled={!selUnit || !p.selectedTrackId || p.role === "GreenNeutral"} onClick={p.onFireSalvo}>
                    Fire salvo
                  </button>
                  <select aria-label="Reserve formation" className="wg-select-sm" value={p.deployTplId} onChange={(e) => p.onDeployTplChange(e.target.value)}>
                    {reserves.map((r) => <option key={r.template_id} value={r.template_id}>{r.platform}</option>)}
                  </select>
                  <button type="button" aria-pressed={p.mapMode === "DEPLOY"} className={p.mapMode === "DEPLOY" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} disabled={p.role === "GreenNeutral"} onClick={() => p.onModeChange(p.mapMode === "DEPLOY" ? "SELECT" : "DEPLOY")}>
                    {p.mapMode === "DEPLOY" ? "Click map to deploy..." : "Commit reserve"}
                  </button>
                  <button type="button" className="wg-btn-xs" disabled={!selUnit} onClick={p.onTestWmdGate} title="Orders a nuclear warhead to confirm the rules engine refuses it">
                    Test the no-WMD rule
                  </button>
                </div>
                {p.auditMsg && <span className="wg-pill-ok">{p.auditMsg}</span>}
              </div>

              <div className="wg-cmd-bottom-strip">
                <div className="wg-orbat-inline" role="group" aria-label="Deployed formations and enemy tracks">
                  {units.slice(0, 14).map((u) => (
                    <button key={u.entity_id} type="button" aria-pressed={u.entity_id === p.selectedUnitId} className={u.entity_id === p.selectedUnitId ? "wg-unit-chip wg-unit-chip-on" : "wg-unit-chip"} onClick={() => p.onSelectUnit(u.entity_id)}>
                      <img src={sidcDataUri(u.sidc_2525e)} alt="" className="wg-sidc-xs" />
                      <span>{u.faction_id === 1 ? "A" : "B"}: {shortCallsign(u.callsign)} ({u.hull_count})</span>
                    </button>
                  ))}
                  {(p.cop?.sensor_tracks ?? []).slice(0, 6).map((t) => (
                    <button key={t.track_id} type="button" aria-pressed={t.track_id === p.selectedTrackId} className={t.track_id === p.selectedTrackId ? "wg-trk-chip wg-unit-chip-on" : "wg-trk-chip"} onClick={() => p.onSelectTrack(t.track_id)}>
                      Track {t.track_id}, CEP {Math.round(t.cep_m)} m
                    </button>
                  ))}
                </div>
                <div className="wg-bda-ticker" role="log" aria-label="Battle damage assessment log">
                  {(p.cop?.bda_feed ?? []).length === 0 ? (
                    <span className="wg-muted">Battle damage assessment: no engagements yet.</span>
                  ) : (
                    (p.cop?.bda_feed ?? []).slice(0, 4).map((b, i) => (
                      <span key={`${b.tick}-${i}`} className="wg-bda-pill">
                        {shortCallsign(b.shooter_callsign)} engaged {shortCallsign(b.target_callsign)} with {shortCallsign(b.munition_sku)}: {b.kills} destroyed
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
