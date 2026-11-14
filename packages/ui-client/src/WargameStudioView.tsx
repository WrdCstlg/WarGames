import React, { useCallback, useEffect, useMemo, useState } from "react";
import type {
  AggregateEquipmentClassName,
  CoalitionSideSpecDto,
  ServiceBranchKindName,
  SessionPurposeKindName,
} from "@polemos/schemas";
import { AcademicDrawerModal, buildAnalystSv, downloadStudioBlob } from "./AcademicDrawerModal.js";
import {
  fetchCountries, fetchCountryDetail, fetchLedger, fetchReplicationPackage, fetchSourcesCatalog,
  postLaunchCoalition, postReplicateRun, postResolveTheaterPosture, postValidateCoalition,
  type AssumptionLedgerEntryDto, type CoalitionRunRecordDto, type CountriesListRespDto,
  type CountryDetailRespDto, type FlashpointDyadDto, type OpenIndexWeightsDto,
  type ReplicationVerifyRespDto, type ResolvedTheaterPostureRespDto, type SourcesCatalogRespDto,
  type ValidateCoalitionRespDto, type VerifyLocalSourcesRespDto,
} from "./coalitionApi.js";
import { DOCTRINE_PRESETS, SERVICE_BRANCH_CATALOG, type DoctrinePreset } from "./forceBranchCatalog.js";
import type { InspectedSourceItem } from "./SourceDrawerModal.js";
import { StepActorsPanel } from "./StepActorsPanel.js";
import { StepBattleAndResultsView } from "./StepBattleAndResultsView.js";
import { StepForcesPanel, type ForceShareMap } from "./StepForcesPanel.js";
import { StepTheaterPanel } from "./StepTheaterPanel.js";
import { DEFAULT_GATEWAY_URL, fetchCatalog, type SessionRoleName, type TheaterDescriptorDto } from "./wargameClient.js";

export type StudioStep = 1 | 2 | 3 | 4;

export function WargameStudioView({ role }: { readonly role: SessionRoleName }): React.JSX.Element {
  const gw = DEFAULT_GATEWAY_URL;
  const [step, setStep] = useState<StudioStep>(1);
  const [asOfYear, setAsOfYear] = useState(2025);
  const [weights, setWeights] = useState<OpenIndexWeightsDto>({
    gdp_weight: 0.2, population_weight: 0.1, personnel_weight: 0.2, expenditure_weight: 0.2, readiness_weight: 0.15, mobilization_weight: 0.15,
  });
  const [listData, setListData] = useState<CountriesListRespDto | null>(null);
  const [globalTheaters, setGlobalTheaters] = useState<readonly TheaterDescriptorDto[]>([]);
  const [detailsMap, setDetailsMap] = useState<ReadonlyMap<string, CountryDetailRespDto>>(new Map());
  const [sources, setSources] = useState<SourcesCatalogRespDto | null>(null);
  const [ledger, setLedger] = useState<readonly AssumptionLedgerEntryDto[]>([]);
  const [sideA, setSideA] = useState<readonly string[]>(["USA", "POL", "LTU"]);
  const [sideB, setSideB] = useState<readonly string[]>(["RUS", "BLR"]);
  const [neutrals, setNeutrals] = useState<readonly string[]>(["FIN"]);
  const [inspectedIso3, setInspectedIso3] = useState("USA");
  const [theaterRef, setTheaterRef] = useState("auto_security_competition");
  const [resolvedPosture, setResolvedPosture] = useState<ResolvedTheaterPostureRespDto | null>(null);
  const [sideAShares, setSideAShares] = useState<ForceShareMap>(DOCTRINE_PRESETS[0]!.shareByClass);
  const [sideBShares, setSideBShares] = useState<ForceShareMap>(DOCTRINE_PRESETS[0]!.shareByClass);
  const [purpose, setPurpose] = useState<SessionPurposeKindName>("SystemExploration");
  const [masterSeed, setMasterSeed] = useState(20261114);
  const [mcRuns, setMcRuns] = useState(80);
  const [extendedUmbrella, setExtendedUmbrella] = useState(true);
  const [tierAList, setTierAList] = useState<readonly string[]>([]);
  const [localStatus, setLocalStatus] = useState<VerifyLocalSourcesRespDto | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [guidedOpen, setGuidedOpen] = useState(false);
  const [validation, setValidation] = useState<ValidateCoalitionRespDto | null>(null);
  const [run, setRun] = useState<CoalitionRunRecordDto | null>(null);
  const [repVerify, setRepVerify] = useState<ReplicationVerifyRespDto | null>(null);
  const [modalItem, setModalItem] = useState<InspectedSourceItem | null>(null);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState("Guided Wargame Studio ready: 171 sovereign states, 24 world theaters, 4-branch OSINT forces.");

  const refreshCatalog = useCallback(async () => {
    try {
      const [cList, cat, srcCat, led] = await Promise.all([
        fetchCountries(gw, role, asOfYear, weights), fetchCatalog(gw), fetchSourcesCatalog(gw, role), fetchLedger(gw, role),
      ]);
      setListData(cList); setGlobalTheaters(cat.global_theaters ?? cat.theaters); setSources(srcCat); setLedger(led);
    } catch (e) {
      setToast(`Gateway connection notice: ${e instanceof Error ? e.message : "offline"}`);
    }
  }, [gw, role, asOfYear, weights]);

  useEffect(() => { void refreshCatalog(); }, [refreshCatalog]);

  useEffect(() => {
    const needed = [...new Set([...sideA, ...sideB, inspectedIso3])].filter(Boolean);
    void Promise.all(needed.map((iso) => fetchCountryDetail(gw, role, iso, asOfYear).catch(() => null))).then((rows) => {
      setDetailsMap((prev) => {
        const next = new Map(prev);
        for (const r of rows) if (r) next.set(r.profile.iso3, r);
        return next;
      });
    });
  }, [gw, role, asOfYear, sideA, sideB, inspectedIso3]);

  useEffect(() => {
    if (sideA.length === 0 || sideB.length === 0) return;
    void postResolveTheaterPosture(gw, role, { as_of_year: asOfYear, side_a_iso3: sideA, side_b_iso3: sideB, requested_theater_ref: theaterRef })
      .then(setResolvedPosture).catch(() => {});
  }, [gw, role, asOfYear, sideA, sideB, theaterRef]);

  const buildSides = async (): Promise<readonly CoalitionSideSpecDto[]> => {
    const all = [...new Set([...sideA, ...sideB])];
    const fetched = await Promise.all(all.map((iso) => detailsMap.get(iso) ?? fetchCountryDetail(gw, role, iso, asOfYear)));
    const byIso = new Map(fetched.map((d) => [d.profile.iso3, d]));
    const front = resolvedPosture?.resolved_theater.id ?? "suwalki_baltic";
    const mk = (side_id: string, name: string, faction_id: number, members: readonly string[], shares: ForceShareMap): CoalitionSideSpecDto => ({
      side_id, name, faction_id, lead_nation: members[0] ?? "USA", members,
      commitments: members.flatMap((iso3) =>
        (byIso.get(iso3)?.inventory.entries ?? []).map((e) => ({
          iso3, front_id: front, equipment_class: e.equipment_class, committed_share: Number((shares[e.equipment_class] ?? 0.35).toFixed(2)),
        })),
      ),
      interoperability_factor: buildAnalystSv(0.88, 0.76, 0.96, "Coalition C2 interoperability"),
      will_to_fight_breakpoint: buildAnalystSv(0.38, 0.26, 0.52, "Operational force-loss breakpoint"),
    });
    return [mk("side_a", "Coalition Side A", 1, sideA, sideAShares), mk("side_b", "Coalition Side B", 2, sideB, sideBShares)];
  };

  const assignSide = (iso3: string, t: "A" | "B" | "N" | "NONE") => {
    setSideA((p) => (t === "A" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
    setSideB((p) => (t === "B" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
    setNeutrals((p) => (t === "N" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
  };

  const setBranchShare = (side: "A" | "B", branch: ServiceBranchKindName, share: number) => {
    const cls = SERVICE_BRANCH_CATALOG.find((b) => b.id === branch)?.classes ?? [];
    const upd = (prev: ForceShareMap): ForceShareMap => {
      const next = { ...prev };
      for (const c of cls) next[c.id] = share;
      return next;
    };
    if (side === "A") setSideAShares(upd); else setSideBShares(upd);
  };

  const setClassShare = (side: "A" | "B", cls: AggregateEquipmentClassName, share: number) => {
    if (side === "A") setSideAShares((p) => ({ ...p, [cls]: share })); else setSideBShares((p) => ({ ...p, [cls]: share }));
  };

  const handleValidate = async () => {
    setBusy(true);
    try {
      const res = await postValidateCoalition(gw, role, { as_of_year: asOfYear, sides: await buildSides(), neutrals, tier_a_inventories_json: tierAList });
      setValidation(res);
      setToast(`Validated ${res.total_allocated_units.toLocaleString()} conserved ready units across ${res.allocated_forces.length} allocations.`);
    } catch (e) { setToast(`Validation rejected: ${e instanceof Error ? e.message : String(e)}`); } finally { setBusy(false); }
  };

  const handleLaunch = async () => {
    setBusy(true); setRepVerify(null);
    try {
      const sides = await buildSides();
      const rec = await postLaunchCoalition(gw, role, {
        scenario_id: `wargame_${(resolvedPosture?.resolved_theater.id ?? "global").replace(/[^a-z0-9_]/gi, "_")}_${asOfYear}`,
        name: `${sideA.join("+")} vs ${sideB.join("+")} (${asOfYear})`,
        session_purpose: purpose, theater_ref: theaterRef, as_of_year: asOfYear, is_backcast: asOfYear === 2021,
        historical_comparison_note: asOfYear === 2021 ? "RAND RR-A2031-1 2021 pre-conflict backcast" : undefined,
        master_seed: masterSeed, campaign_ticks: 8, mc_runs: mcRuns, enable_extended_umbrella: extendedUmbrella,
        sides, neutrals, tier_a_inventories_json: tierAList,
      });
      setRun(rec); setLedger(rec.assumption_ledger_snapshot); setStep(4);
      setToast(`Adjudicated ${rec.run_id} [${rec.theater_posture ?? "Core"}]: ECS SHA-256 ${rec.final_state_sha256.slice(0, 14)}...`);
    } catch (e) { setToast(`Launch failed: ${e instanceof Error ? e.message : String(e)}`); } finally { setBusy(false); }
  };

  const selectedSet = useMemo(() => new Set([...sideA, ...sideB, ...neutrals]), [sideA, sideB, neutrals]);
  const isCore = (resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";

  return (
    <div className="wg-studio-shell">
      <nav className="wg-stepper" aria-label="Guided Wargame Workflow Steps">
        {([
          [1, "1. Countries & Alliances", `${sideA.join("+") || "?"} vs ${sideB.join("+") || "?"}`],
          [2, "2. Theater (Core vs Periphery)", `${resolvedPosture?.resolved_theater.name ?? "Auto"} [${isCore ? "CORE" : "PERIPHERY"}]`],
          [3, "3. Ground / Air / Navy Forces", "4 Service Branches & 20 Classes"],
          [4, "4. Live Map COP & Outcomes", run ? `Run ${run.run_id}` : "Tactical Map + Sweep"],
        ] as const).map(([num, title, sub]) => (
          <button key={num} type="button" className={step === num ? "wg-step-btn wg-step-btn-on" : "wg-step-btn"} onClick={() => setStep(num)}>
            <strong>{title}</strong>
            <span>{sub}</span>
          </button>
        ))}
        <button type="button" className={drawerOpen ? "wg-btn wg-btn-pri" : "wg-btn"} onClick={() => setDrawerOpen((v) => !v)}>
          Academic Data &amp; Sources ({sources?.manifest.datasets.length ?? 16})
        </button>
      </nav>
      <div className="wg-toast">{toast}</div>

      {step === 1 && (
        <StepActorsPanel
          asOfYear={asOfYear} availableYears={listData?.available_years ?? [2025, 2021]}
          countries={listData?.countries ?? []} flashpoints={listData?.flashpoint_dyads ?? []}
          sideA={sideA} sideB={sideB} neutrals={neutrals} inspectedIso3={inspectedIso3} onYearChange={setAsOfYear}
          onApplyPreset={(fp: FlashpointDyadDto) => { setSideA(fp.side_a_hint); setSideB(fp.side_b_hint); setNeutrals(fp.neutral_hint); setTheaterRef("auto_security_competition"); setToast(`Loaded ${fp.dyad_id}: defaulted to Primary Security Competition (${fp.theater_ref}).`); }}
          onApplyBloc={(m, t) => { const v = m.filter((x) => (listData?.countries ?? []).some((c) => c.iso3 === x)); if (t === "A") { setSideA(v); setSideB((p) => p.filter((x) => !v.includes(x))); } else { setSideB(v); setSideA((p) => p.filter((x) => !v.includes(x))); } setTheaterRef("auto_security_competition"); }}
          onAssignSide={assignSide} onSwapSides={() => { setSideA(sideB); setSideB(sideA); }}
          onInspectCountry={setInspectedIso3} onOpenSourcesDrawer={() => setDrawerOpen(true)} onNextStep={() => setStep(2)}
        />
      )}
      {step === 2 && (
        <StepTheaterPanel
          sideA={sideA} sideB={sideB} theaterRef={theaterRef} globalTheaters={globalTheaters}
          resolvedPosture={resolvedPosture} onTheaterChange={setTheaterRef} onPrevStep={() => setStep(1)} onNextStep={() => setStep(3)}
        />
      )}
      {step === 3 && (
        <StepForcesPanel
          sideA={sideA} sideB={sideB} detailsByIso3={detailsMap} sideAShares={sideAShares} sideBShares={sideBShares}
          resolvedPosture={resolvedPosture} purpose={purpose} masterSeed={masterSeed} mcRuns={mcRuns}
          extendedUmbrella={extendedUmbrella} validation={validation} busy={busy}
          onApplyDoctrine={(dp: DoctrinePreset, t) => { if (t !== "B") setSideAShares(dp.shareByClass); if (t !== "A") setSideBShares(dp.shareByClass); setToast(`Applied ${dp.label} doctrine preset (${t}).`); }}
          onSetBranchShare={setBranchShare} onSetClassShare={setClassShare}
          onPurposeChange={setPurpose} onMasterSeedChange={setMasterSeed} onMcRunsChange={setMcRuns}
          onExtendedUmbrellaChange={setExtendedUmbrella} onValidate={() => void handleValidate()}
          onLaunchCampaign={() => void handleLaunch()} onPrevStep={() => setStep(2)}
        />
      )}
      {step === 4 && (
        <StepBattleAndResultsView
          role={role} validation={validation} run={run} repVerify={repVerify}
          onPrevStep={() => setStep(3)} onRerunCampaign={() => void handleLaunch()}
          onOpenSourcesDrawer={() => setDrawerOpen(true)} onOpenInjectsModal={() => setGuidedOpen(true)}
          onExportAar={() => { if (run) downloadStudioBlob(`${run.run_id}-aar.md`, "text/markdown", run.aar_markdown); }}
          onExportSweepCsv={() => { if (!run) return; const sw = run.sweep_report; downloadStudioBlob(`${run.run_id}-sweep.csv`, "text/csv", ["section,metric,val,low,high", ...Object.entries(sw.regime_probabilities).map(([k, v]) => `REGIME,${k},${v.toFixed(6)},,`), ...sw.tornado_bars.map((t) => `TORNADO,${t.parameter_name},${t.base_metric.toFixed(6)},${t.low_metric.toFixed(6)},${t.high_metric.toFixed(6)}`)].join("\n")); }}
          onExportRepPkg={() => { if (run) void fetchReplicationPackage(gw, role, run.run_id).then((pkg) => downloadStudioBlob(`${run.run_id}-replication.json`, "application/json", JSON.stringify(pkg, null, 2))); }}
          onVerifyReplay={() => { if (run) void fetchReplicationPackage(gw, role, run.run_id).then((pkg) => postReplicateRun(gw, role, pkg)).then((v) => { setRepVerify(v); setToast(`Bit-exact replay: ${v.bit_identical}`); }); }}
        />
      )}

      <AcademicDrawerModal
        gw={gw} role={role} asOfYear={asOfYear} drawerOpen={drawerOpen} guidedOpen={guidedOpen}
        weights={weights} balanceRows={listData?.balance_rows ?? []} countries={listData?.countries ?? []}
        selectedIso3Set={selectedSet} detail={detailsMap.get(inspectedIso3) ?? null} sources={sources}
        ledger={ledger} run={run} repVerify={repVerify} tierAList={tierAList} localStatus={localStatus} modalItem={modalItem}
        onWeightsChange={setWeights} onSetDrawerOpen={setDrawerOpen} onSetGuidedOpen={setGuidedOpen}
        onSetModalItem={setModalItem} onSetLedger={setLedger} onSetTierAList={setTierAList}
        onSetLocalStatus={setLocalStatus} onRefreshCatalog={refreshCatalog} onToast={setToast}
      />
    </div>
  );
}

export default WargameStudioView;
