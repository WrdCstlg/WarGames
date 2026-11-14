import React, { useRef } from "react";
import type { SourcedValueDto } from "@polemos/schemas";
import {
  fetchLedger, postClassroomInject, postRflexOverride, postVerifyLocalSources,
  type AssumptionLedgerEntryDto, type CoalitionRunRecordDto, type CountriesListRespDto,
  type CountryDetailRespDto, type OpenIndexWeightsDto, type ReplicationVerifyRespDto,
  type SourcesCatalogRespDto, type VerifyLocalSourcesRespDto,
} from "./coalitionApi.js";
import { useDialogFocusTrap } from "./CountryCombobox.js";
import { SeminarAndBalancePanel } from "./SeminarAndBalancePanel.js";
import { SourceDrawerModal, type InspectedSourceItem } from "./SourceDrawerModal.js";
import { TierAAndInjectsModal } from "./TierAAndInjectsModal.js";
import type { SessionRoleName } from "./wargameClient.js";

const TIER_A_CSV_TEMPLATE = [
  "iso3,as_of_year,equipment_class,platform_label,low,value,high,readiness,confidence,source_id,locator,retrieved_on",
  "POL,2025,MainBattleTank,K2GF / M1A2 SEPv3 Brigade,280,320,360,0.82,Likely,polish_mod_2025,MoND Budget Brief p.14,2026-11-14",
].join("\n");

export function downloadStudioBlob(filename: string, mime: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = Object.assign(document.createElement("a"), { href: url, download: filename });
  a.click();
  URL.revokeObjectURL(url);
}

export const buildAnalystSv = (value: number, low: number, high: number, locator: string): SourcedValueDto => ({
  value, low, high, source_id: "polemos_seminar_analyst_v1", locator, retrieved_on: "2026-11-14", confidence: "Likely", tier: "ANALYST_AUTHORED",
});

export interface StudioModalsAndDrawerProps {
  readonly gw: string;
  readonly role: SessionRoleName;
  readonly asOfYear: number;
  readonly drawerOpen: boolean;
  readonly guidedOpen: boolean;
  readonly weights: OpenIndexWeightsDto;
  readonly balanceRows: CountriesListRespDto["balance_rows"];
  readonly countries: CountriesListRespDto["countries"];
  readonly selectedIso3Set: ReadonlySet<string>;
  readonly detail: CountryDetailRespDto | null;
  readonly sources: SourcesCatalogRespDto | null;
  readonly ledger: readonly AssumptionLedgerEntryDto[];
  readonly run: CoalitionRunRecordDto | null;
  readonly repVerify: ReplicationVerifyRespDto | null;
  readonly tierAList: readonly string[];
  readonly localStatus: VerifyLocalSourcesRespDto | null;
  readonly modalItem: InspectedSourceItem | null;
  readonly onWeightsChange: (next: OpenIndexWeightsDto) => void;
  readonly onSetDrawerOpen: (open: boolean) => void;
  readonly onSetGuidedOpen: (open: boolean) => void;
  readonly onSetModalItem: (item: InspectedSourceItem | null) => void;
  readonly onSetLedger: (entries: readonly AssumptionLedgerEntryDto[]) => void;
  readonly onSetTierAList: (next: readonly string[]) => void;
  readonly onSetLocalStatus: (st: VerifyLocalSourcesRespDto) => void;
  readonly onRefreshCatalog: () => Promise<void>;
  readonly onToast: (msg: string) => void;
}

export function AcademicDrawerModal(p: StudioModalsAndDrawerProps): React.JSX.Element {
  const drawerRef = useRef<HTMLDivElement | null>(null);
  useDialogFocusTrap(p.drawerOpen, () => p.onSetDrawerOpen(false), drawerRef);
  return (
    <>
      {p.drawerOpen && (
        <div className="wg-modal-backdrop" onClick={() => p.onSetDrawerOpen(false)} role="presentation">
          <div ref={drawerRef} tabIndex={-1} className="wg-drawer-panel" role="dialog" aria-modal="true" aria-label="OSINT Sources and Static Force Balance" onClick={(e) => e.stopPropagation()}>
            <div className="wg-sec-hdr">
              <span>OSINT Provenance, Static Force Balance &amp; 16 Data Sources</span>
              <button type="button" className="wg-btn-xs" onClick={() => p.onSetDrawerOpen(false)}>Close [Esc]</button>
            </div>
            <SeminarAndBalancePanel
              role={p.role} weights={p.weights} balanceRows={p.balanceRows} selectedIso3Set={p.selectedIso3Set}
              detail={p.detail} sources={p.sources} ledger={p.ledger} run={p.run} repVerify={p.repVerify}
              onWeightsChange={p.onWeightsChange} onOpenSource={p.onSetModalItem} onOpenGuidedModal={() => p.onSetGuidedOpen(true)}
              onSubmitRflex={(s, v, r) => {
                void postRflexOverride(p.gw, p.role, {
                  target_scope: s, override_value: buildAnalystSv(v, Math.max(0.05, v * 0.85), Math.min(2, v * 1.15), "RFLEX override"), rationale: r,
                }).then(() => fetchLedger(p.gw, p.role)).then(p.onSetLedger);
              }}
              onExportAar={() => { if (p.run) downloadStudioBlob(`${p.run.run_id}-aar.md`, "text/markdown", p.run.aar_markdown); }}
              onExportCsv={() => {
                const hdr = "iso3,name,year,posture,cinc,tellis_res,tellis_perf,tellis_mil,composite\n";
                const rows = p.balanceRows.map((r) =>
                  `${r.iso3},"${r.name}",${r.as_of_year},${r.deterrence_posture},${r.cinc_or_proxy_share.toFixed(6)},${r.tellis_resources_score.toFixed(4)},${r.tellis_performance_score.toFixed(4)},${r.tellis_military_score.toFixed(4)},${r.open_composite_score.toFixed(4)}`,
                );
                downloadStudioBlob(`polemos-balance-${p.asOfYear}.csv`, "text/csv", hdr + rows.join("\n"));
              }}
              onExportSweepCsv={() => {}} onExportRepPkg={() => {}} onVerifyReplay={() => {}}
            />
          </div>
        </div>
      )}
      <TierAAndInjectsModal
        open={p.guidedOpen} role={p.role} asOfYear={p.asOfYear} countries={p.countries}
        tierAList={p.tierAList} localStatus={p.localStatus} onUpdateTierAList={p.onSetTierAList}
        onVerifyLocal={() => {
          void postVerifyLocalSources(p.gw, p.role).then((st) => {
            p.onSetLocalStatus(st);
            void p.onRefreshCatalog();
            const loaded = st.status_items.filter((i) => i.present).length + (st.extended_status_items ?? []).filter((i) => i.present).length;
            p.onToast(`Verified data/local/: ${loaded}/6 local datasets loaded.`);
          });
        }}
        onApplyInject={(c, s, r) => { void postClassroomInject(p.gw, p.role, { inject_code: c, target_side: s, rationale: r }).then(() => fetchLedger(p.gw, p.role)).then(p.onSetLedger); }}
        onDownloadCsvTemplate={() => downloadStudioBlob("polemos-tier-a-template.csv", "text/csv", TIER_A_CSV_TEMPLATE)}
        onStatusMsg={p.onToast} onClose={() => p.onSetGuidedOpen(false)}
      />
      <SourceDrawerModal item={p.modalItem} onClose={() => p.onSetModalItem(null)} />
    </>
  );
}
