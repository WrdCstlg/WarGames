import React, { useCallback, useEffect, useMemo, useState } from "react";
import type { CoalitionSideSpecDto, SessionPurposeKindName, SourcedValueDto } from "@polemos/schemas";
import {
  EQUIPMENT_CLASSES, fetchCountries, fetchCountryDetail, fetchLedger, fetchReplicationPackage, fetchSourcesCatalog,
  postClassroomInject, postLaunchCoalition, postReplicateRun, postRflexOverride, postValidateCoalition, postVerifyLocalSources,
  type AssumptionLedgerEntryDto, type CoalitionRunRecordDto, type CountriesListRespDto, type CountryDetailRespDto,
  type FlashpointDyadDto, type OpenIndexWeightsDto, type ReplicationVerifyRespDto, type SourcesCatalogRespDto,
  type ValidateCoalitionRespDto, type VerifyLocalSourcesRespDto,
} from "./coalitionApi.js";
import { CoalitionBuilderPanel } from "./CoalitionBuilderPanel.js";
import { DeterrenceAndSweepPanel } from "./DeterrenceAndSweepPanel.js";
import { SeminarAndBalancePanel } from "./SeminarAndBalancePanel.js";
import { SourceDrawerModal, type InspectedSourceItem } from "./SourceDrawerModal.js";
import { TierAAndInjectsModal } from "./TierAAndInjectsModal.js";
import { DEFAULT_GATEWAY_URL, fetchCatalog, type SessionRoleName, type TheaterDescriptorDto } from "./wargameClient.js";

const analystSourced = (value: number, low: number, high: number, locator: string): SourcedValueDto => ({
  value, low, high, source_id: "polemos_seminar_analyst_v1", locator, retrieved_on: "2026-11-13", confidence: "Likely", tier: "ANALYST_AUTHORED",
});

const TIER_A_CSV_TEMPLATE = [
  "iso3,as_of_year,equipment_class,platform_label,low,value,high,readiness,confidence,source_id,locator,retrieved_on",
  "POL,2025,MainBattleTank,K2GF / M1A2 SEPv3 Brigade,280,320,360,0.82,Likely,polish_mod_2025,MoND Budget Brief p.14,2026-11-13",
  "TWN,2025,MultiroleFighter,F-16V Block 70 Wing,130,140,150,0.80,High,roc_ndr_2025,National Defense Report Ch.3,2026-11-13",
].join("\n");

function downloadBlob(filename: string, mime: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = Object.assign(document.createElement("a"), { href: url, download: filename });
  a.click();
  URL.revokeObjectURL(url);
}

export function CoalitionLabView({ role }: { readonly role: SessionRoleName }): React.JSX.Element {
  const gw = DEFAULT_GATEWAY_URL;
  const [asOfYear, setAsOfYear] = useState(2025);
  const [weights, setWeights] = useState<OpenIndexWeightsDto>({
    gdp_weight: 0.2, population_weight: 0.1, personnel_weight: 0.2, expenditure_weight: 0.2, readiness_weight: 0.15, mobilization_weight: 0.15,
  });
  const [listData, setListData] = useState<CountriesListRespDto | null>(null);
  const [theaters, setTheaters] = useState<readonly TheaterDescriptorDto[]>([]);
  const [detail, setDetail] = useState<CountryDetailRespDto | null>(null);
  const [sources, setSources] = useState<SourcesCatalogRespDto | null>(null);
  const [ledger, setLedger] = useState<readonly AssumptionLedgerEntryDto[]>([]);
  const [sideA, setSideA] = useState<readonly string[]>(["USA", "POL", "LTU"]);
  const [sideB, setSideB] = useState<readonly string[]>(["RUS", "BLR"]);
  const [neutrals, setNeutrals] = useState<readonly string[]>(["FIN"]);
  const [inspectedIso3, setInspectedIso3] = useState("USA");
  const [theaterRef, setTheaterRef] = useState("suwalki_baltic");
  const [purpose, setPurpose] = useState<SessionPurposeKindName>("SystemExploration");
  const [commitShare, setCommitShare] = useState(0.35);
  const [masterSeed, setMasterSeed] = useState(20261112);
  const [mcRuns, setMcRuns] = useState(64);
  const [extendedUmbrella, setExtendedUmbrella] = useState(true);
  const [tierAList, setTierAList] = useState<readonly string[]>([]);
  const [localStatus, setLocalStatus] = useState<VerifyLocalSourcesRespDto | null>(null);
  const [guidedOpen, setGuidedOpen] = useState(false);
  const [validation, setValidation] = useState<ValidateCoalitionRespDto | null>(null);
  const [run, setRun] = useState<CoalitionRunRecordDto | null>(null);
  const [repVerify, setRepVerify] = useState<ReplicationVerifyRespDto | null>(null);
  const [modalItem, setModalItem] = useState<InspectedSourceItem | null>(null);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState("Open-Source Coalition Lab ready. Select any recognized states or UCDP presets and run exploratory sweep.");

  const refreshCatalog = useCallback(async () => {
    try {
      const [cList, cDet, srcCat, led] = await Promise.all([
        fetchCountries(gw, role, asOfYear, weights),
        fetchCountryDetail(gw, role, inspectedIso3, asOfYear),
        fetchSourcesCatalog(gw, role),
        fetchLedger(gw, role),
      ]);
      setListData(cList); setDetail(cDet); setSources(srcCat); setLedger(led);
    } catch (e) {
      setToast(`Gateway warning: ${e instanceof Error ? e.message : "offline"}`);
    }
  }, [gw, role, asOfYear, weights, inspectedIso3]);

  useEffect(() => { void fetchCatalog(gw).then((c) => setTheaters(c.theaters)).catch(() => {}); }, [gw]);
  useEffect(() => { void refreshCatalog(); }, [refreshCatalog]);

  const buildSides = async (): Promise<readonly CoalitionSideSpecDto[]> => {
    const allMembers = [...new Set([...sideA, ...sideB])];
    const details = await Promise.all(allMembers.map((iso) => fetchCountryDetail(gw, role, iso, asOfYear)));
    const classMap = new Map(details.map((d) => [d.profile.iso3, d.inventory.entries.map((e) => e.equipment_class)]));
    const mk = (side_id: string, name: string, faction_id: number, members: readonly string[]): CoalitionSideSpecDto => ({
      side_id, name, faction_id, lead_nation: members[0] ?? "USA", members,
      commitments: members.flatMap((iso3) =>
        (classMap.get(iso3) ?? EQUIPMENT_CLASSES).map((equipment_class) => ({ iso3, front_id: theaterRef, equipment_class, committed_share: commitShare })),
      ),
      interoperability_factor: analystSourced(0.88, 0.75, 0.96, "Seminar coalition C2 interoperability baseline"),
      will_to_fight_breakpoint: analystSourced(0.38, 0.25, 0.55, "Conventional force-loss operational breakpoint"),
    });
    return [mk("side_a", "Coalition Side A", 1, sideA), mk("side_b", "Coalition Side B", 2, sideB)];
  };

  const assignSide = (iso3: string, target: "A" | "B" | "N" | "NONE"): void => {
    setSideA((p) => (target === "A" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
    setSideB((p) => (target === "B" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
    setNeutrals((p) => (target === "N" ? [...p.filter((x) => x !== iso3), iso3] : p.filter((x) => x !== iso3)));
  };

  const applyPreset = (d: FlashpointDyadDto): void => {
    const nextRef = d.dyad_id === "DYAD-SOUTH-ASIA" ? "auto_dyad" : d.theater_ref;
    setSideA(d.side_a_hint); setSideB(d.side_b_hint); setNeutrals(d.neutral_hint); setTheaterRef(nextRef);
    setToast(`Loaded UCDP flashpoint preset: ${d.dyad_id} -> ${nextRef}`);
  };

  const applyBloc = (members: readonly string[], target: "A" | "B"): void => {
    const valid = members.filter((m) => (listData?.countries ?? []).some((c) => c.iso3 === m));
    if (target === "A") {
      setSideA(valid); setSideB((p) => p.filter((x) => !valid.includes(x))); setNeutrals((p) => p.filter((x) => !valid.includes(x)));
    } else {
      setSideB(valid); setSideA((p) => p.filter((x) => !valid.includes(x))); setNeutrals((p) => p.filter((x) => !valid.includes(x)));
    }
    setToast(`Assigned ${valid.length} treaty allies to Side ${target}.`);
  };

  const handleValidate = async (): Promise<void> => {
    setBusy(true);
    try {
      const sides = await buildSides();
      const res = await postValidateCoalition(gw, role, { as_of_year: asOfYear, sides, neutrals, tier_a_inventories_json: tierAList });
      setValidation(res);
      setToast(`Validated ${res.total_allocated_units} conserved units across ${res.allocated_forces.length} allocations.`);
    } catch (e) {
      setToast(`Validation rejected: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleLaunch = async (): Promise<void> => {
    setBusy(true); setRepVerify(null);
    try {
      const sides = await buildSides();
      const rec = await postLaunchCoalition(gw, role, {
        scenario_id: `coalition_${theaterRef.replace(/[^a-z0-9_]/gi, "_")}_${asOfYear}`,
        name: `${sideA.join("+")} vs ${sideB.join("+")} (${asOfYear})`,
        session_purpose: purpose, theater_ref: theaterRef, as_of_year: asOfYear,
        is_backcast: asOfYear === 2021,
        historical_comparison_note: asOfYear === 2021 ? "RAND RR-A2031-1 2021 pre-conflict baseline backcast" : undefined,
        master_seed: masterSeed, campaign_ticks: 8, mc_runs: mcRuns, enable_extended_umbrella: extendedUmbrella,
        sides, neutrals, tier_a_inventories_json: tierAList,
      });
      setRun(rec); setLedger(rec.assumption_ledger_snapshot);
      void fetchCatalog(gw).then((c) => setTheaters(c.theaters)).catch(() => {});
      setToast(`Completed ${rec.run_id} (${rec.scenario.theater_ref}): ECS SHA-256 ${rec.final_state_sha256.slice(0, 14)}...`);
    } catch (e) {
      setToast(`Campaign rejected: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRflex = async (target_scope: string, v: number, rationale: string): Promise<void> => {
    try {
      await postRflexOverride(gw, role, {
        target_scope,
        override_value: analystSourced(v, Math.max(0.05, v * 0.85), Math.min(2.0, v * 1.15), "White-Cell RFLEX seminar adjudication"),
        rationale,
      });
      setLedger(await fetchLedger(gw, role));
      setToast(`Logged RFLEX override on ${target_scope} = ${v}`);
    } catch (e) {
      setToast(`RFLEX rejected: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const selectedSet = useMemo(() => new Set([...sideA, ...sideB, ...neutrals]), [sideA, sideB, neutrals]);

  return (
    <>
      <div className="wg-toast">{toast}</div>
      <div className="wg-lab-grid">
        <CoalitionBuilderPanel
          role={role} asOfYear={asOfYear} availableYears={listData?.available_years ?? [2025, 2021]}
          countries={listData?.countries ?? []} flashpoints={listData?.flashpoint_dyads ?? []}
          allianceHints={listData?.alliance_hints ?? []} theaters={theaters}
          sideA={sideA} sideB={sideB} neutrals={neutrals} inspectedIso3={inspectedIso3}
          theaterRef={theaterRef} purpose={purpose} commitShare={commitShare} masterSeed={masterSeed}
          mcRuns={mcRuns} extendedUmbrella={extendedUmbrella} tierACount={tierAList.length} busy={busy}
          onYearChange={setAsOfYear} onApplyPreset={applyPreset} onApplyBloc={applyBloc} onAssignSide={assignSide}
          onInspectCountry={setInspectedIso3} onTheaterChange={setTheaterRef} onPurposeChange={setPurpose}
          onCommitShareChange={setCommitShare} onMasterSeedChange={setMasterSeed} onMcRunsChange={setMcRuns}
          onExtendedUmbrellaChange={setExtendedUmbrella} onOpenGuidedModal={() => setGuidedOpen(true)}
          onValidate={() => void handleValidate()} onLaunchCampaign={() => void handleLaunch()}
        />
        <DeterrenceAndSweepPanel validation={validation} run={run} />
        <SeminarAndBalancePanel
          role={role} weights={weights} balanceRows={listData?.balance_rows ?? []} selectedIso3Set={selectedSet}
          detail={detail} sources={sources} ledger={ledger} run={run} repVerify={repVerify}
          onWeightsChange={setWeights} onOpenSource={setModalItem} onOpenGuidedModal={() => setGuidedOpen(true)}
          onSubmitRflex={(s, v, r) => void handleRflex(s, v, r)}
          onExportAar={() => { if (run) downloadBlob(`${run.run_id}-aar.md`, "text/markdown", run.aar_markdown); }}
          onExportCsv={() => {
            const hdr = "iso3,name,year,posture,cinc_or_share,tellis_res,tellis_perf,tellis_mil,open_composite\n";
            const body = (listData?.balance_rows ?? []).map((r) => `${r.iso3},"${r.name}",${r.as_of_year},${r.deterrence_posture},${r.cinc_or_proxy_share.toFixed(6)},${r.tellis_resources_score.toFixed(4)},${r.tellis_performance_score.toFixed(4)},${r.tellis_military_score.toFixed(4)},${r.open_composite_score.toFixed(4)}`).join("\n");
            downloadBlob(`polemos-static-balance-${asOfYear}.csv`, "text/csv", hdr + body);
          }}
          onExportSweepCsv={() => {
            if (!run) return;
            const sw = run.sweep_report;
            const regRows = Object.entries(sw.regime_probabilities).map(([k, v]) => `REGIME,${k},${v.toFixed(6)},,`);
            const tornRows = sw.tornado_bars.map((t) => `TORNADO,${t.parameter_name},${t.base_metric.toFixed(6)},${t.low_metric.toFixed(6)},${t.high_metric.toFixed(6)}`);
            downloadBlob(`${run.run_id}-mc-sweep.csv`, "text/csv", ["section,metric,value_or_base,low,high", ...regRows, ...tornRows].join("\n"));
          }}
          onExportRepPkg={() => {
            if (!run) return;
            void fetchReplicationPackage(gw, role, run.run_id).then((pkg) => {
              downloadBlob(`${run.run_id}-replication.json`, "application/json", JSON.stringify(pkg, null, 2));
              setToast(`Exported replication package for ${run.run_id} (zero Tier L rows).`);
            }).catch((e) => setToast(`Export error: ${e instanceof Error ? e.message : String(e)}`));
          }}
          onVerifyReplay={() => {
            if (!run) return;
            void fetchReplicationPackage(gw, role, run.run_id).then((pkg) => postReplicateRun(gw, role, pkg))
              .then((v) => { setRepVerify(v); setToast(`Bit-identical replay check: ${v.bit_identical}`); })
              .catch((e) => setToast(`Replay check error: ${e instanceof Error ? e.message : String(e)}`));
          }}
        />
      </div>
      <TierAAndInjectsModal
        open={guidedOpen} role={role} asOfYear={asOfYear} countries={listData?.countries ?? []}
        tierAList={tierAList} localStatus={localStatus} onUpdateTierAList={setTierAList}
        onVerifyLocal={() => {
          void postVerifyLocalSources(gw, role).then((st) => {
            setLocalStatus(st); void refreshCatalog();
            setToast(`Verified data/local/: ${st.status_items.filter((i) => i.present).length}/3 datasets present.`);
          }).catch((e) => setToast(`Local verify error: ${e instanceof Error ? e.message : String(e)}`));
        }}
        onApplyInject={(inject_code, target_side, rationale) => {
          void postClassroomInject(gw, role, { inject_code, target_side, rationale }).then(async () => {
            setLedger(await fetchLedger(gw, role));
            setToast(`Applied classroom inject ${inject_code} on ${target_side}`);
          }).catch((e) => setToast(`Inject rejected: ${e instanceof Error ? e.message : String(e)}`));
        }}
        onDownloadCsvTemplate={() => downloadBlob("polemos-tier-a-template.csv", "text/csv", TIER_A_CSV_TEMPLATE)}
        onStatusMsg={setToast}
        onClose={() => setGuidedOpen(false)}
      />
      <SourceDrawerModal item={modalItem} onClose={() => setModalItem(null)} />
    </>
  );
}

export default CoalitionLabView;
