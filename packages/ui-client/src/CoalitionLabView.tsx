import React, { useCallback, useEffect, useMemo, useState } from "react";
import type { CoalitionSideSpecDto, SessionPurposeKindName, SourcedValueDto } from "@polemos/schemas";
import {
  EQUIPMENT_CLASSES, fetchCountries, fetchCountryDetail, fetchLedger, fetchReplicationPackage,
  fetchSourcesCatalog, postLaunchCoalition, postReplicateRun, postRflexOverride, postValidateCoalition,
  type AssumptionLedgerEntryDto, type CoalitionRunRecordDto, type CountriesListRespDto, type CountryDetailRespDto,
  type FlashpointDyadDto, type OpenIndexWeightsDto, type ReplicationVerifyRespDto, type SourcesCatalogRespDto, type ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import { CoalitionBuilderPanel } from "./CoalitionBuilderPanel.js";
import { DeterrenceAndSweepPanel } from "./DeterrenceAndSweepPanel.js";
import { SeminarAndBalancePanel } from "./SeminarAndBalancePanel.js";
import { SourceDrawerModal, type InspectedSourceItem } from "./SourceDrawerModal.js";
import { DEFAULT_GATEWAY_URL, fetchCatalog, type SessionRoleName, type TheaterDescriptorDto } from "./wargameClient.js";

const analystSourced = (value: number, low: number, high: number, locator: string): SourcedValueDto => ({
  value, low, high, source_id: "polemos_seminar_analyst_v1", locator, retrieved_on: "2026-11-12", confidence: "Likely", tier: "ANALYST_AUTHORED",
});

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
  const [tierAJson, setTierAJson] = useState("");
  const [validation, setValidation] = useState<ValidateCoalitionRespDto | null>(null);
  const [run, setRun] = useState<CoalitionRunRecordDto | null>(null);
  const [repVerify, setRepVerify] = useState<ReplicationVerifyRespDto | null>(null);
  const [modalItem, setModalItem] = useState<InspectedSourceItem | null>(null);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState("Open-Source Coalition Lab ready. Select states or UCDP presets and run exploratory sweep.");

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
    setSideA(d.side_a_iso3); setSideB(d.side_b_iso3); setNeutrals([]); setTheaterRef(d.theater_ref);
    setToast(`Loaded UCDP flashpoint preset: ${d.title} (${d.source_id})`);
  };

  const tierAList = tierAJson.trim() ? [tierAJson.trim()] : [];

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
        scenario_id: `coalition_${theaterRef}_${asOfYear}`, name: `${sideA.join("+")} vs ${sideB.join("+")} (${asOfYear})`,
        session_purpose: purpose, theater_ref: theaterRef, as_of_year: asOfYear,
        is_backcast: asOfYear === 2021,
        historical_comparison_note: asOfYear === 2021 ? "RAND RR-A2031-1 2021 pre-conflict baseline backcast" : undefined,
        master_seed: masterSeed, campaign_ticks: 8, mc_runs: mcRuns, enable_extended_umbrella: extendedUmbrella,
        sides, neutrals, tier_a_inventories_json: tierAList,
      });
      setRun(rec); setLedger(rec.assumption_ledger_snapshot);
      setToast(`Completed ${rec.run_id}: ECS SHA-256 ${rec.final_state_sha256.slice(0, 14)}...`);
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
          countries={listData?.countries ?? []} flashpoints={listData?.flashpoint_dyads ?? []} theaters={theaters}
          sideA={sideA} sideB={sideB} neutrals={neutrals} inspectedIso3={inspectedIso3}
          theaterRef={theaterRef} purpose={purpose} commitShare={commitShare} masterSeed={masterSeed}
          mcRuns={mcRuns} extendedUmbrella={extendedUmbrella} tierAJson={tierAJson} busy={busy}
          onYearChange={setAsOfYear} onApplyPreset={applyPreset} onAssignSide={assignSide}
          onInspectCountry={setInspectedIso3} onTheaterChange={setTheaterRef} onPurposeChange={setPurpose}
          onCommitShareChange={setCommitShare} onMasterSeedChange={setMasterSeed} onMcRunsChange={setMcRuns}
          onExtendedUmbrellaChange={setExtendedUmbrella} onTierAJsonChange={setTierAJson}
          onValidate={() => void handleValidate()} onLaunchCampaign={() => void handleLaunch()}
        />
        <DeterrenceAndSweepPanel validation={validation} run={run} />
        <SeminarAndBalancePanel
          role={role} weights={weights} balanceRows={listData?.balance_rows ?? []} selectedIso3Set={selectedSet}
          detail={detail} sources={sources} ledger={ledger} run={run} repVerify={repVerify}
          onWeightsChange={setWeights} onOpenSource={setModalItem}
          onSubmitRflex={(s, v, r) => void handleRflex(s, v, r)}
          onExportAar={() => { if (run) downloadBlob(`${run.run_id}-aar.md`, "text/markdown", run.aar_markdown); }}
          onExportCsv={() => {
            const hdr = "iso3,name,year,posture,cinc_or_share,tellis_res,tellis_perf,tellis_mil,open_composite\n";
            const body = (listData?.balance_rows ?? []).map((r) => `${r.iso3},"${r.name}",${r.as_of_year},${r.deterrence_posture},${r.cinc_or_proxy_share.toFixed(6)},${r.tellis_resources_score.toFixed(4)},${r.tellis_performance_score.toFixed(4)},${r.tellis_military_score.toFixed(4)},${r.open_composite_score.toFixed(4)}`).join("\n");
            downloadBlob(`polemos-static-balance-${asOfYear}.csv`, "text/csv", hdr + body);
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
      <SourceDrawerModal item={modalItem} onClose={() => setModalItem(null)} />
    </>
  );
}

export default CoalitionLabView;
