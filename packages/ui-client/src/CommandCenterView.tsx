import React, { useEffect, useMemo } from "react";
import type { AggregateEquipmentClassName } from "@polemos/schemas";
import { AcademicDrawerModal, downloadStudioBlob } from "./AcademicDrawerModal.js";
import { buildCampaignResultsSummary } from "./campaignResultsModel.js";
import { fetchReplicationPackage, postReplicateRun } from "./coalitionApi.js";
import { ALL_BRANCHES_AUTO, setManualBranchShares } from "./commandCenterUtils.js";
import { CommandDrilldownModals } from "./CommandDrilldownModals.js";
import { CommandLaunchAndMapDeck } from "./CommandLaunchAndMapDeck.js";
import { CommandOutcomesDeck } from "./CommandOutcomesDeck.js";
import { CommandSetupRail } from "./CommandSetupRail.js";
import type { DoctrinePreset } from "./forceBranchCatalog.js";
import { ReaderGuideDialog } from "./ReaderGuideDialog.js";
import { buildResultsCsv } from "./resultsCsv.js";
import { useCommandCenterController } from "./useCommandCenterController.js";
import { STEP_SECONDS, type SessionRoleName } from "./wargameClient.js";

export interface CommandCenterViewProps {
  readonly role: SessionRoleName;
  readonly guideOpen: boolean;
  readonly onGuideOpenChange: (open: boolean) => void;
  readonly onScenarioSummaryChange?: (summary: string) => void;
}

export function CommandCenterView({ role, guideOpen, onGuideOpenChange, onScenarioSummaryChange }: CommandCenterViewProps): React.JSX.Element {
  const c = useCommandCenterController(role);
  const countries = c.listData?.countries ?? [];
  const knownIso3 = new Set(countries.map((ct) => ct.iso3));
  const openGuide = () => onGuideOpenChange(true);
  const resultsSummary = useMemo(
    () => buildCampaignResultsSummary(c.run, c.cop, countries),
    [c.run, c.cop, countries],
  );
  const exportAar = () => {
    if (c.run) downloadStudioBlob(`${c.run.run_id}-aar.md`, "text/markdown", c.run.aar_markdown);
  };
  const rosterIncomplete = c.roster.rosterErrorCode === "ROSTER_INCOMPLETE" || c.sideA.length === 0 || c.sideB.length === 0;
  const launchBlockedReason =
    c.sideA.length === 0 && c.sideB.length === 0
      ? "Both sides need at least one country"
      : c.sideA.length === 0
        ? "Side A needs at least one country"
        : c.sideB.length === 0
          ? "Side B needs at least one country"
          : null;

  useEffect(() => {
    onScenarioSummaryChange?.(c.scenarioSummary);
  }, [c.scenarioSummary, onScenarioSummaryChange]);

  return (
    <div className="wg-studio-shell">
      <div className="wg-toast" role="status" aria-live="polite">{c.toast}</div>
      <div className={c.unfoldPhase === "HORIZON_COMPLETE" && c.hasLaunchedInSession ? "wg-cmd-grid wg-cmd-grid-analyze" : "wg-cmd-grid"}>
        <CommandSetupRail
          roster={c.roster} dispatchRoster={c.dispatchRoster}
          asOfYear={c.asOfYear} availableYears={c.listData?.available_years ?? [2025, 2021]}
          countries={c.listData?.countries ?? []} flashpoints={c.listData?.flashpoint_dyads ?? []}
          allianceHints={c.listData?.alliance_hints ?? []}
          globalTheaters={c.catalog?.global_theaters ?? c.catalog?.theaters ?? []} detailsByIso3={c.detailsMap}
          theaterRef={c.theaterRef} theaterArchetype={c.theaterArchetype} resolvedPosture={c.resolvedPosture}
          sideAShares={c.sideAShares} sideBShares={c.sideBShares}
          autoTheater={c.autoTheater} autoBranches={c.autoBranches} autoRunParams={c.autoRunParams}
          rationaleBullets={c.rationaleBullets} horizonTicks={c.horizonTicks} horizonHours={c.horizonHours} mcRuns={c.mcRuns}
          masterSeed={c.masterSeed} extendedUmbrella={c.extendedUmbrella} purpose={c.purpose}
          onAutoSolveAll={() => { c.dispatchRoster({ type: "REQUEST_AUTO_SOLVE_ALL" }); c.setAutoTheater(true); c.setAutoBranches(ALL_BRANCHES_AUTO); c.setAutoRunParams(true); c.setSolveNonce((n) => n + 1); }}
          onYearChange={c.setAsOfYear}
          onOpenActorsModal={() => c.setActiveModal("ACTORS")}
          onToggleAutoTheater={() => c.setAutoTheater((v) => !v)}
          onTheaterRefChange={(r) => { c.setTheaterRef(r); c.setAutoTheater(r === "auto_security_competition"); }}
          onToggleBranchAuto={(br) => c.setAutoBranches((p) => ({ ...p, [br]: !p[br] }))}
          onSetBranchShare={(s, br, sh) => { c.setAutoBranches((p) => ({ ...p, [br]: false })); if (s === "A") c.setSideAShares((p) => setManualBranchShares(p, br, sh)); else c.setSideBShares((p) => setManualBranchShares(p, br, sh)); }}
          onApplyDoctrine={(dp: DoctrinePreset) => { c.setAutoBranches({ GroundForces: false, AirForce: false, NavalForces: false, JointEnablers: false }); c.setSideAShares(dp.shareByClass); c.setSideBShares(dp.shareByClass); c.setToast(`Applied ${dp.label} manual doctrine.`); }}
          onOpenForcesModal={() => c.setActiveModal("FORCES")}
          onToggleAutoRunParams={() => c.setAutoRunParams((v) => !v)}
          onHorizonTicksChange={(n) => { c.setAutoRunParams(false); c.setHorizonTicks(n); }}
          onHorizonHoursChange={(h) => { c.setAutoRunParams(false); c.setHorizonHours(h); }}
          onMcRunsChange={(n) => { c.setAutoRunParams(false); c.setMcRuns(n); }}
          onMasterSeedChange={(n) => { c.setAutoRunParams(false); c.setMasterSeed(n); }}
          onExtendedUmbrellaChange={(b) => { c.setAutoRunParams(false); c.setExtendedUmbrella(b); }}
          onPurposeChange={(p) => { c.setAutoRunParams(false); c.setPurpose(p); }}
        />

        <CommandLaunchAndMapDeck
          role={role} hasLaunchedInSession={c.hasLaunchedInSession} stageTab={c.stageTab}
          {...(c.standbyNotice ? { standbyNotice: c.standbyNotice } : {})}
          launchBlockedReason={launchBlockedReason} run={c.run} pinnedRun={c.pinnedRun} coaDiff={c.coaDiff} resultsSummary={resultsSummary}
          cop={c.cop} catalog={c.catalog} landPolys={c.landPolys}
          coalition={{
            sideA: c.sideA,
            sideB: c.sideB,
            neutrals: c.neutrals,
            capitals: countries.map((ct) => ({ iso3: ct.iso3, name: ct.name, lat: ct.capital_lat_deg, lon: ct.capital_lon_deg })),
            lsgByIso3: c.resolvedPosture?.boulding_lsg_by_iso3 ?? {},
            isPeriphery: c.resolvedPosture?.posture === "PeripheryExpeditionary",
          }}
          plws={c.plws} busy={c.busy}
          unfoldPhase={c.unfoldPhase} horizonTicks={c.horizonTicks} speed={c.speed} stepDtS={c.stepDtS} aiOpfor={c.aiOpfor}
          basemap={c.basemap} mapMode={c.mapMode} selectedUnitId={c.selUnitId} selectedTrackId={c.selTrkId}
          selectedSku={c.sku} salvoCount={c.salvo} deployTplId={c.deployTpl} auditMsg={c.auditMsg}
          onStageTabChange={c.setStageTab}
          onLaunchAndUnfold={() => void c.executeLaunch(false)} onFastForward={() => void c.executeLaunch(true)}
          onTogglePlayPause={() => c.setUnfoldPhase((p) => (p === "UNFOLDING_LIVE" ? "PAUSED" : "UNFOLDING_LIVE"))}
          onStepOneTick={() => void c.postStep(c.gw, role, c.stepDtS || STEP_SECONDS, 1, c.aiOpfor, c.stepDtS === 0).then(() => c.refreshCop(false))}
          onSpeedChange={c.setSpeed} onStepDtChange={c.setStepDtS} onToggleAiOpfor={() => c.setAiOpfor((v) => !v)}
          onPinBaseline={c.pinBaselineRun} onComparePinned={c.compareWithPinned}
          onBasemapChange={c.setBasemap} onModeChange={c.setMapMode} onSelectUnit={c.setSelUnitId} onSelectTrack={c.setSelTrkId}
          onSkuChange={c.setSku} onSalvoChange={c.setSalvo} onDeployTplChange={c.setDeployTpl}
          onFireSalvo={() => { if (!c.selUnit || !c.selTrkId) return; const wpn = c.catalog?.weapons.find((w) => w.sku === c.sku); void c.sendOrd("ENG", "EngageOrder", { target_track_or_node_id: c.selTrkId, munition_sku_id: c.sku, salvo_count: c.salvo, max_range_m: wpn?.max_range_m ?? 180000 }).then(() => c.refreshCop(false)); }}
          onTestWmdGate={() => { void c.sendOrd("WMD", "EngageOrder", { target_track_or_node_id: 202, munition_sku_id: "SKU-B61-12-THERMONUCLEAR", salvo_count: 1, max_range_m: 150000 }).catch((e) => c.setAuditMsg(`No-WMD rule held, nuclear order refused: ${e instanceof Error ? e.message : String(e)}`)); }}
          onMapAction={(la, lo) => { const p = c.mapMode === "DEPLOY" ? c.postDeploy(c.gw, role, c.deployTpl, Number(la.toFixed(4)), Number(lo.toFixed(4))) : c.sendOrd("MOV", "MoveOrder", { waypoints: [{ lat_deg: Number(la.toFixed(4)), lon_deg: Number(lo.toFixed(4)), alt_m: c.selUnit?.alt_m ?? 0 }], speed_limit_mps: c.selUnit?.max_speed_mps ?? 20, domain: c.selUnit?.domain ?? "Land" }); void p.then(() => { c.setMapMode("SELECT"); return c.refreshCop(false); }).catch((e) => c.setToast(String(e))); }}
          onOpenRdmModal={() => c.setActiveModal("OUTCOMES")} onExportAar={exportAar}
          onOpenGuide={openGuide} onToast={c.setToast}
        />

        <CommandOutcomesDeck
          role={role} busy={c.busy} rosterIncomplete={rosterIncomplete} stageTab={c.stageTab}
          resolvedPosture={c.resolvedPosture} validation={c.validation}
          run={c.run} summary={resultsSummary} repVerify={c.repVerify} unfoldHistory={c.unfoldHistory}
          onToggleResultsView={() => c.setStageTab((t) => (t === "RESULTS" ? "MAP" : "RESULTS"))}
          onValidate={() => void c.handleValidate()} onOpenOutcomesModal={() => c.setActiveModal("OUTCOMES")}
          onOpenSourcesDrawer={() => c.setDrawerOpen(true)} onOpenInjectsModal={() => c.setGuidedOpen(true)}
          onOpenGuide={openGuide} onExportAar={exportAar}
          onExportSweepCsv={() => { if (c.run && resultsSummary) downloadStudioBlob(`${c.run.run_id}-results.csv`, "text/csv", buildResultsCsv({ ...resultsSummary.inputs, runId: c.run.run_id, scenarioName: c.run.scenario.name, seed: c.run.scenario.master_seed, horizonS: c.run.campaign_ticks * STEP_SECONDS })); }}
          onExportRepPkg={() => { if (c.run) void fetchReplicationPackage(c.gw, role, c.run.run_id).then((pkg) => downloadStudioBlob(`${c.run!.run_id}-replication.json`, "application/json", JSON.stringify(pkg, null, 2))); }}
          onVerifyReplay={() => { if (c.run) void fetchReplicationPackage(c.gw, role, c.run.run_id).then((pkg) => postReplicateRun(c.gw, role, pkg)).then((v) => { c.setRepVerify(v); c.setToast(v.bit_identical ? "Reproduced exactly: the replication package regenerates the same result." : "Not reproduced: the replication package gave a different result."); }); }}
        />
      </div>

      <ReaderGuideDialog open={guideOpen} onClose={() => onGuideOpenChange(false)} />

      <CommandDrilldownModals
        activeModal={c.activeModal} asOfYear={c.asOfYear} availableYears={c.listData?.available_years ?? [2025, 2021]}
        countries={c.listData?.countries ?? []} flashpoints={c.listData?.flashpoint_dyads ?? []} detailsByIso3={c.detailsMap}
        sideA={c.sideA} sideB={c.sideB} neutrals={c.neutrals} inspectedIso3={c.inspectedIso3}
        sideAShares={c.sideAShares} sideBShares={c.sideBShares} resolvedPosture={c.resolvedPosture}
        purpose={c.purpose} masterSeed={c.masterSeed} mcRuns={c.mcRuns} extendedUmbrella={c.extendedUmbrella}
        validation={c.validation} run={c.run} busy={c.busy} onClose={() => c.setActiveModal("NONE")}
        onYearChange={c.setAsOfYear} onApplyPreset={c.applyPreset}
        onApplyBloc={(m, t) => c.dispatchRoster({ type: "ADD_BLOC", side: t, members: m, knownIso3 })}
        onAssignSide={(iso3, target) => c.dispatchRoster({ type: "ASSIGN_SIDE", iso3, target, knownIso3 })}
        onSwapSides={() => c.dispatchRoster({ type: "SWAP_SIDES" })}
        onInspectCountry={c.setInspectedIso3} onOpenSourcesDrawer={() => c.setDrawerOpen(true)}
        onApplyDoctrine={(dp, t) => { c.setAutoBranches({ GroundForces: false, AirForce: false, NavalForces: false, JointEnablers: false }); if (t !== "B") c.setSideAShares(dp.shareByClass); if (t !== "A") c.setSideBShares(dp.shareByClass); }}
        onSetBranchShare={(s, br, sh) => { c.setAutoBranches((p) => ({ ...p, [br]: false })); if (s === "A") c.setSideAShares((p) => setManualBranchShares(p, br, sh)); else c.setSideBShares((p) => setManualBranchShares(p, br, sh)); }}
        onSetClassShare={(s: "A" | "B", cls: AggregateEquipmentClassName, sh: number) => { if (s === "A") c.setSideAShares((p) => ({ ...p, [cls]: sh })); else c.setSideBShares((p) => ({ ...p, [cls]: sh })); }}
        onPurposeChange={(p) => { c.setAutoRunParams(false); c.setPurpose(p); }}
        onMasterSeedChange={(s) => { c.setAutoRunParams(false); c.setMasterSeed(s); }}
        onMcRunsChange={(n) => { c.setAutoRunParams(false); c.setMcRuns(n); }}
        onExtendedUmbrellaChange={(b) => { c.setAutoRunParams(false); c.setExtendedUmbrella(b); }}
        onValidate={() => void c.handleValidate()} onLaunchFromModal={() => void c.executeLaunch(false)}
      />

      <AcademicDrawerModal
        gw={c.gw} role={role} asOfYear={c.asOfYear} drawerOpen={c.drawerOpen} guidedOpen={c.guidedOpen}
        weights={c.weights} balanceRows={c.listData?.balance_rows ?? []} countries={c.listData?.countries ?? []}
        selectedIso3Set={new Set([...c.sideA, ...c.sideB, ...c.neutrals])} detail={c.detailsMap.get(c.inspectedIso3) ?? null}
        sources={c.sources} ledger={c.ledger} run={c.run} repVerify={c.repVerify} tierAList={c.tierAList}
        localStatus={c.localStatus} modalItem={c.modalItem} onWeightsChange={c.setWeights}
        onSetDrawerOpen={c.setDrawerOpen} onSetGuidedOpen={c.setGuidedOpen} onSetModalItem={c.setModalItem}
        onSetLedger={c.setLedger} onSetTierAList={c.setTierAList} onSetLocalStatus={c.setLocalStatus}
        onRefreshCatalog={c.refreshCatalog} onToast={c.setToast}
      />
    </div>
  );
}

export default CommandCenterView;
