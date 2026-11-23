import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import type { ServiceBranchKindName, SessionPurposeKindName } from "@polemos/schemas";
import {
  GatewayApiError, fetchCountries, fetchCountryDetail, fetchLedger, fetchRunById, fetchSourcesCatalog,
  postCoherentAutoPlan, postCompareRuns, postLaunchCoalition, postValidateCoalition,
  type AssumptionLedgerEntryDto, type CoaCompareRespDto, type CoalitionRunRecordDto, type CountriesListRespDto,
  type CountryDetailRespDto, type FlashpointDyadDto, type OpenIndexWeightsDto,
  type ReplicationVerifyRespDto, type ResolvedTheaterPostureRespDto, type SourcesCatalogRespDto,
  type ValidateCoalitionRespDto, type VerifyLocalSourcesRespDto,
} from "./coalitionApi.js";
import { ALL_BRANCHES_AUTO, buildCoalitionSidesPayload, buildStandbyPreviewCop, formatLiveScenarioSummary, mergeAutoBranchShares, sampleCopTick, summarizeAutoPlanToast } from "./commandCenterUtils.js";
import type { CommandModalKind } from "./CommandDrilldownModals.js";
import type { UnfoldPhase } from "./CommandLaunchAndMapDeck.js";
import type { UnfoldTickSample } from "./CommandOutcomesDeck.js";
import type { BranchAutoLocks } from "./CommandSetupRail.js";
import { DOCTRINE_PRESETS } from "./forceBranchCatalog.js";
import { applyRosterAction, INITIAL_ROSTER_STATE } from "./rosterReducer.js";
import type { InspectedSourceItem } from "./SourceDrawerModal.js";
import type { ForceShareMap } from "./StepForcesPanel.js";
import { fmtHPlus } from "./staffBriefModel.js";
import { DEFAULT_GATEWAY_URL, STEP_SECONDS, fetchCatalog, fetchCop, fetchGeoPolygons, openPlwsWireProbe, postDeploy, postOrder, postStep, roleFaction, type BasemapStyle, type CatalogResponseData, type CopResponseData, type LandPoly, type MapMode, type PlwsFrameSummary, type SessionRoleName } from "./wargameClient.js";

export function useCommandCenterController(role: SessionRoleName) {
  const gw = DEFAULT_GATEWAY_URL;
  const [asOfYear, setAsOfYear] = useState(2025);
  const [weights, setWeights] = useState<OpenIndexWeightsDto>({
    gdp_weight: 0.2, population_weight: 0.1, personnel_weight: 0.2, expenditure_weight: 0.2, readiness_weight: 0.15, mobilization_weight: 0.15,
  });
  const [listData, setListData] = useState<CountriesListRespDto | null>(null);
  const [catalog, setCatalog] = useState<CatalogResponseData | null>(null);
  const [landPolys, setLandPolys] = useState<readonly LandPoly[]>([]);
  const [detailsMap, setDetailsMap] = useState<ReadonlyMap<string, CountryDetailRespDto>>(new Map());
  const [sources, setSources] = useState<SourcesCatalogRespDto | null>(null);
  const [ledger, setLedger] = useState<readonly AssumptionLedgerEntryDto[]>([]);

  const [roster, dispatchRoster] = useReducer(applyRosterAction, INITIAL_ROSTER_STATE);
  const { focusIso3, sideA, sideB, neutrals, mode, completeAlliesNonce } = roster;
  const autoBelligerents = mode === "auto";
  const [inspectedIso3, setInspectedIso3] = useState("USA");
  const [theaterRef, setTheaterRef] = useState("auto_security_competition");
  const [theaterArchetype, setTheaterArchetype] = useState("CONTINENTAL_COMBINED_ARMS");
  const [resolvedPosture, setResolvedPosture] = useState<ResolvedTheaterPostureRespDto | null>(null);
  const [sideAShares, setSideAShares] = useState<ForceShareMap>(DOCTRINE_PRESETS[0]!.shareByClass);
  const [sideBShares, setSideBShares] = useState<ForceShareMap>(DOCTRINE_PRESETS[0]!.shareByClass);
  const [autoTheater, setAutoTheater] = useState(true);
  const [autoBranches, setAutoBranches] = useState<BranchAutoLocks>(ALL_BRANCHES_AUTO);
  const [autoRunParams, setAutoRunParams] = useState(true);
  const [rationaleBullets, setRationaleBullets] = useState<readonly string[]>([]);

  const [horizonTicks, setHorizonTicks] = useState(12);
  const [horizonHours, setHorizonHours] = useState(168);
  const [stepDtS, setStepDtS] = useState(STEP_SECONDS);
  const [mcRuns, setMcRuns] = useState(120);
  const [masterSeed, setMasterSeed] = useState(20261114);
  const [extendedUmbrella, setExtendedUmbrella] = useState(true);
  const [purpose, setPurpose] = useState<SessionPurposeKindName>("SystemExploration");
  const [pinnedRun, setPinnedRun] = useState<CoalitionRunRecordDto | null>(null);
  const [coaDiff, setCoaDiff] = useState<CoaCompareRespDto | null>(null);

  const [hasLaunchedInSession, setHasLaunchedInSession] = useState(false); const [stageTab, setStageTab] = useState<"MAP" | "RESULTS">("MAP");
  const [cop, setCop] = useState<CopResponseData | null>(null); const [plws, setPlws] = useState<PlwsFrameSummary | null>(null);
  const [unfoldPhase, setUnfoldPhase] = useState<UnfoldPhase>("STANDBY"); const [unfoldHistory, setUnfoldHistory] = useState<readonly UnfoldTickSample[]>([]);
  const [speed, setSpeed] = useState(1); const [aiOpfor, setAiOpfor] = useState(true);
  const [basemap, setBasemap] = useState<BasemapStyle>("VECTOR"); const [mapMode, setMapMode] = useState<MapMode>("SELECT");
  const [selUnitId, setSelUnitId] = useState<number | null>(null); const [selTrkId, setSelTrkId] = useState<number | null>(null);
  const [sku, setSku] = useState("SKU-AIM120D"); const [salvo, setSalvo] = useState(6);
  const [deployTpl, setDeployTpl] = useState("blue_af_f35"); const [auditMsg, setAuditMsg] = useState("");

  const [tierAList, setTierAList] = useState<readonly string[]>([]);
  const [localStatus, setLocalStatus] = useState<VerifyLocalSourcesRespDto | null>(null);
  const [activeModal, setActiveModal] = useState<CommandModalKind>("NONE");
  const [drawerOpen, setDrawerOpen] = useState(false); const [guidedOpen, setGuidedOpen] = useState(false);
  const [validation, setValidation] = useState<ValidateCoalitionRespDto | null>(null);
  const [run, setRun] = useState<CoalitionRunRecordDto | null>(null);
  const [repVerify, setRepVerify] = useState<ReplicationVerifyRespDto | null>(null);
  const [modalItem, setModalItem] = useState<InspectedSourceItem | null>(null);
  const [busy, setBusy] = useState(false); const [solveNonce, setSolveNonce] = useState(0);
  const [toast, setToast] = useState("Ready: auto-select suggests coherent parties, theater, and forces; your manual edits are protected.");

  const refreshCop = useCallback(async (resetHist = false): Promise<CopResponseData | null> => {
    try {
      const next = await fetchCop(gw, role);
      setCop(next);
      const list = next.truth_units ?? next.own_units;
      setSelUnitId((p) => (list.some((u) => u.entity_id === p && u.hull_count > 0) ? p : list[0]?.entity_id ?? null));
      setSelTrkId((p) => (next.sensor_tracks.some((t) => t.track_id === p) ? p : next.sensor_tracks[0]?.track_id ?? p));
      const snap = sampleCopTick(next);
      setUnfoldHistory((prev) => (resetHist ? [snap] : [...prev.filter((x) => x.tick !== snap.tick), snap].slice(-24)));
      return next;
    } catch { return null; }
  }, [gw, role]);

  const refreshCatalog = useCallback(async () => {
    try {
      const [cList, cat, srcCat, led] = await Promise.all([
        fetchCountries(gw, role, asOfYear, weights), fetchCatalog(gw), fetchSourcesCatalog(gw, role), fetchLedger(gw, role),
      ]);
      setListData(cList); setCatalog(cat); setSources(srcCat); setLedger(led);
      const f = roleFaction(role);
      const t = cat.reserves.find((r) => f === 0 || r.faction_id === f);
      if (t) setDeployTpl(t.template_id);
    } catch (e) { setToast(`Gateway warning: ${e instanceof Error ? e.message : "offline"}`); }
  }, [gw, role, asOfYear, weights]);

  const runIdRef = useRef<string | null>(null); runIdRef.current = run?.run_id ?? null;
  const prevRoleRef = useRef(role);
  useEffect(() => { void fetchGeoPolygons().then(setLandPolys); }, []);
  useEffect(() => {
    if (prevRoleRef.current !== role) { prevRoleRef.current = role; setCop(null); setPinnedRun(null); setRun(null); setCoaDiff(null); setRepVerify(null); setLedger([]); }
    void refreshCatalog();
    if (hasLaunchedInSession) void refreshCop(false);
    if (runIdRef.current) void fetchRunById(gw, role, runIdRef.current).then(setRun).catch(() => {});
  }, [refreshCatalog, refreshCop, hasLaunchedInSession, gw, role]);
  useEffect(() => (hasLaunchedInSession && cop ? openPlwsWireProbe(gw, cop.run_id, role, setPlws) : undefined), [hasLaunchedInSession, gw, cop?.run_id, cop?.tick_index, role]);

  useEffect(() => {
    const needed = [...new Set([...sideA, ...sideB, inspectedIso3])].filter(Boolean);
    void Promise.all(needed.map((iso) => fetchCountryDetail(gw, role, iso, asOfYear).catch(() => null))).then((rows) => {
      setDetailsMap((prev) => { const next = new Map(prev); for (const r of rows) if (r) next.set(r.profile.iso3, r); return next; });
    });
  }, [gw, role, asOfYear, sideA, sideB, inspectedIso3]);

  const activeAutoBranches = useMemo(() => (Object.keys(autoBranches) as ServiceBranchKindName[]).filter((b) => autoBranches[b]), [autoBranches]);
  const autoPlanKey = [solveNonce, asOfYear, focusIso3, completeAlliesNonce, autoBelligerents ? "AB1" : `AB0:${sideA.join(",")}:${sideB.join(",")}:${neutrals.join(",")}`, autoTheater ? "AT1" : `AT0:${theaterRef}`, `AF:${activeAutoBranches.join(",")}`, autoRunParams ? "AR1" : "AR0"].join("|");
  const latestLocksRef = useRef(autoBranches); latestLocksRef.current = autoBranches;
  const reqSeqRef = useRef(1); const handledCompleteRef = useRef(0);
  const activeSeqRef = useRef(roster.activeRequestSeq); activeSeqRef.current = roster.activeRequestSeq;

  useEffect(() => {
    let cancelled = false;
    const isCompleteAllies = completeAlliesNonce > handledCompleteRef.current;
    handledCompleteRef.current = completeAlliesNonce;
    const seq = Math.max(reqSeqRef.current, activeSeqRef.current) + 1;
    reqSeqRef.current = seq;
    dispatchRoster({ type: "BUMP_REQUEST_SEQ", requestSeq: seq });

    void postCoherentAutoPlan(gw, role, {
      as_of_year: asOfYear, focus_iso3: focusIso3, auto_belligerents: autoBelligerents,
      ...(isCompleteAllies ? { complete_allies: true } : {}),
      current_side_a: sideA, current_side_b: sideB, current_neutrals: neutrals,
      auto_theater: autoTheater, current_theater_ref: theaterRef,
      auto_force_branches: activeAutoBranches, auto_run_params: autoRunParams,
    }).then((plan) => {
      if (cancelled || seq < reqSeqRef.current) return;
      dispatchRoster({
        type: "APPLY_AUTO_PLAN", requestSeq: seq, sideA: plan.side_a_iso3, sideB: plan.side_b_iso3, neutrals: plan.neutrals_iso3,
        basis: isCompleteAllies ? "completed with treaty allies" : `auto-select around ${focusIso3}`, fromCompleteAllies: isCompleteAllies,
      });
      if (autoTheater) setTheaterRef(plan.theater_ref);
      setResolvedPosture(plan.resolved_posture); setTheaterArchetype(plan.theater_domain_archetype); setRationaleBullets(plan.rationale_bullets);
      setSideAShares((p) => mergeAutoBranchShares(p, plan.side_a_class_shares, latestLocksRef.current));
      setSideBShares((p) => mergeAutoBranchShares(p, plan.side_b_class_shares, latestLocksRef.current));
      if (autoRunParams) {
        setExtendedUmbrella(plan.enable_extended_umbrella); setHorizonTicks(plan.campaign_horizon_ticks);
        setMcRuns(plan.mc_runs); setMasterSeed(plan.master_seed); setPurpose(plan.session_purpose);
      }
      setToast(summarizeAutoPlanToast(plan));
    }).catch((err: unknown) => {
      if (cancelled || seq < reqSeqRef.current) return;
      if (err instanceof GatewayApiError && err.code === "ROSTER_INCOMPLETE") {
        dispatchRoster({ type: "MARK_ROSTER_INCOMPLETE" });
        setToast("Each side needs at least one country before theater and force posture can update.");
      }
    });
    return () => { cancelled = true; };
  }, [autoPlanKey, gw, role]);

  useEffect(() => {
    if (unfoldPhase !== "UNFOLDING_LIVE" || !hasLaunchedInSession || role === "GreenNeutral") return undefined;
    const timer = globalThis.setInterval(() => {
      void postStep(gw, role, stepDtS || STEP_SECONDS, speed, aiOpfor, stepDtS === 0).then(() => refreshCop(false)).then((next) => {
        if (next && next.tick_index >= horizonTicks) {
          setUnfoldPhase("HORIZON_COMPLETE");
          setToast(`Engagement window complete at ${fmtHPlus(next.sim_elapsed_seconds ?? next.tick_index * STEP_SECONDS)}. Press Play to continue past it.`);
        }
      }).catch(() => {});
    }, 950);
    return () => globalThis.clearInterval(timer);
  }, [unfoldPhase, hasLaunchedInSession, gw, role, speed, stepDtS, aiOpfor, horizonTicks, refreshCop]);

  const executeLaunch = async (fastForward: boolean) => {
    if (sideA.length === 0 || sideB.length === 0) return;
    setUnfoldPhase("STANDBY"); setBusy(true); setRepVerify(null); setCoaDiff(null);
    try {
      const front = resolvedPosture?.resolved_theater.id ?? "suwalki_baltic";
      const sides = await buildCoalitionSidesPayload(gw, role, asOfYear, front, sideA, sideB, sideAShares, sideBShares, detailsMap);
      const rec = await postLaunchCoalition(gw, role, {
        scenario_id: `cmd_${front.replace(/[^a-z0-9_]/gi, "_")}_${asOfYear}`,
        name: `${sideA.join("+")} vs ${sideB.join("+")} (${asOfYear})`,
        session_purpose: purpose, theater_ref: autoTheater ? "auto_security_competition" : theaterRef,
        as_of_year: asOfYear, is_backcast: asOfYear === 2021,
        historical_comparison_note: asOfYear === 2021 ? "RAND RR-A2031-1 2021 pre-conflict backcast" : undefined,
        master_seed: masterSeed, campaign_ticks: fastForward ? horizonTicks : 0, campaign_horizon_hours: horizonHours, mc_runs: mcRuns,
        enable_extended_umbrella: extendedUmbrella, sides, neutrals, tier_a_inventories_json: tierAList,
      });
      setRun(rec); setLedger(rec.assumption_ledger_snapshot); setHasLaunchedInSession(true);
      await refreshCop(true);
      setStageTab(fastForward ? "RESULTS" : "MAP");
      setUnfoldPhase(fastForward ? "HORIZON_COMPLETE" : "UNFOLDING_LIVE");
      setToast(fastForward ? `Fast-forward complete to ${fmtHPlus(horizonTicks * STEP_SECONDS)}. The commander's summary and results are shown.` : "Forces deployed at H-hour. The engagement is unfolding on the map; the bottom line is on the right.");
    } catch (e) { setToast(`Launch failed: ${e instanceof Error ? e.message : String(e)}`); } finally { setBusy(false); }
  };

  const handleValidate = async () => {
    if (sideA.length === 0 || sideB.length === 0) return;
    setBusy(true);
    try {
      const front = resolvedPosture?.resolved_theater.id ?? "suwalki_baltic";
      const sides = await buildCoalitionSidesPayload(gw, role, asOfYear, front, sideA, sideB, sideAShares, sideBShares, detailsMap);
      const res = await postValidateCoalition(gw, role, { as_of_year: asOfYear, sides, neutrals, tier_a_inventories_json: tierAList });
      setValidation(res); setToast(`Force accounting holds: ${res.total_allocated_units.toLocaleString()} ready platforms committed, none beyond national inventory.`);
    } catch (e) { setToast(`Validation rejected: ${e instanceof Error ? e.message : String(e)}`); } finally { setBusy(false); }
  };

  const displayCop = hasLaunchedInSession ? cop : buildStandbyPreviewCop(role, resolvedPosture?.resolved_theater ?? catalog?.global_theaters?.[0]);
  const standbyNotice = hasLaunchedInSession ? undefined : "No simulation running for these parties yet -- review setup and press Launch simulation";
  const units = displayCop?.truth_units ?? displayCop?.own_units ?? [];
  const selUnit = units.find((u) => u.entity_id === selUnitId) ?? null;
  useEffect(() => { if (selUnit) setSku(selUnit.primary_sku); }, [selUnit?.entity_id]);

  const sendOrd = (pfx: string, kind: string, payload: Record<string, unknown>) =>
    selUnit ? postOrder(gw, role, {
      order_id: `${pfx}-${Date.now()}`, issuer_id: `${role}-HQ`, faction_id: selUnit.faction_id,
      target_unit_ids: [selUnit.entity_id], issued_tick: displayCop?.tick_index ?? 0,
      c2_channel: selUnit.domain === "Subsurface" ? "AcousticSub" : "Satcom", payload_type: kind, payload: { kind, ...payload },
    }) : Promise.resolve();

  const applyPreset = (fp: FlashpointDyadDto) => { setAutoTheater(true); dispatchRoster({ type: "REQUEST_FLASHPOINT", preset: fp }); };
  const pinBaselineRun = () => { if (run) { setPinnedRun(run); setCoaDiff(null); setToast(`Pinned baseline COA: ${run.scenario.name}`); } };
  const compareWithPinned = () => { if (pinnedRun && run && pinnedRun.run_id !== run.run_id) void postCompareRuns(gw, role, pinnedRun.run_id, run.run_id).then(setCoaDiff).catch((e) => setToast(`Compare failed: ${String(e)}`)); };
  const scenarioSummary = formatLiveScenarioSummary(sideA, sideB, listData?.countries ?? [], resolvedPosture?.resolved_theater.name, autoTheater, asOfYear, run?.run_id);

  return {
    gw, roster, asOfYear, setAsOfYear, weights, setWeights, listData, catalog, landPolys, detailsMap, sources, ledger, setLedger,
    focusIso3, sideA, sideB, neutrals, dispatchRoster, inspectedIso3, setInspectedIso3,
    theaterRef, setTheaterRef, theaterArchetype, resolvedPosture, sideAShares, setSideAShares, sideBShares, setSideBShares,
    autoBelligerents, autoTheater, setAutoTheater, autoBranches, setAutoBranches, autoRunParams, setAutoRunParams,
    rationaleBullets, horizonTicks, setHorizonTicks, horizonHours, setHorizonHours, stepDtS, setStepDtS, mcRuns, setMcRuns, masterSeed, setMasterSeed, extendedUmbrella, setExtendedUmbrella,
    purpose, setPurpose, hasLaunchedInSession, stageTab, setStageTab, cop: displayCop, standbyNotice, plws, unfoldPhase, setUnfoldPhase, unfoldHistory, speed, setSpeed, aiOpfor, setAiOpfor,
    basemap, setBasemap, mapMode, setMapMode, selUnitId, setSelUnitId, selTrkId, setSelTrkId, sku, setSku, salvo, setSalvo,
    deployTpl, setDeployTpl, auditMsg, setAuditMsg, tierAList, setTierAList, localStatus, setLocalStatus,
    activeModal, setActiveModal, drawerOpen, setDrawerOpen, guidedOpen, setGuidedOpen, validation, run, pinnedRun, coaDiff, pinBaselineRun, compareWithPinned, repVerify, setRepVerify,
    modalItem, setModalItem, busy, toast, setToast, setSolveNonce, selUnit, scenarioSummary, refreshCop, refreshCatalog, executeLaunch, handleValidate, sendOrd, applyPreset,
    postDeploy, postStep,
  };
}
