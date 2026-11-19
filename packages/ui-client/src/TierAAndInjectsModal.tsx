import React, { useRef, useState } from "react";
import type { AggregateEquipmentClassName, CountryProfileDto, ForceInventoryDto, SourceConfidenceName } from "@polemos/schemas";
import { EQUIPMENT_CLASSES, type VerifyLocalSourcesRespDto } from "./coalitionApi.js";
import { useDialogFocusTrap } from "./CountryCombobox.js";
import { SERVICE_BRANCH_CATALOG } from "./forceBranchCatalog.js";
import { plainLabel } from "./staffBriefModel.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface TierAAndInjectsModalProps {
  readonly open: boolean;
  readonly role: SessionRoleName;
  readonly asOfYear: number;
  readonly countries: readonly CountryProfileDto[];
  readonly tierAList: readonly string[];
  readonly localStatus: VerifyLocalSourcesRespDto | null;
  readonly onUpdateTierAList: (next: readonly string[]) => void;
  readonly onVerifyLocal: () => void;
  readonly onApplyInject: (code: string, targetSide: string, rationale: string) => void;
  readonly onDownloadCsvTemplate: () => void;
  readonly onStatusMsg: (msg: string) => void;
  readonly onClose: () => void;
}

const CONFIDENCES: readonly SourceConfidenceName[] = ["High", "Likely", "Low"];
const INJECT_CODES = [
  "MUNITIONS_EMBARGO",
  "CYBER_C2_DISRUPTION",
  "RESERVE_MOBILIZATION_SURGE",
  "ALLIANCE_DETERRENCE_SIGNAL",
] as const;
const CLASS_OPTIONS = SERVICE_BRANCH_CATALOG.flatMap((b) => b.classes);

export function parseTierACsvToJsonList(csvText: string, fallbackYear: number): string[] {
  const lines = csvText.split(/\r?\n/).map((l) => l.trim()).filter((l) => l.length > 0 && !l.startsWith("#"));
  if (lines.length < 2) throw new Error("the file needs a header line and at least one data row");
  const byIso = new Map<string, ForceInventoryDto>();
  for (const rawLine of lines.slice(1)) {
    const cols = rawLine.split(",").map((c) => c.trim().replace(/^"|"$/g, ""));
    if (cols.length < 12) throw new Error(`each row needs 12 columns, found ${cols.length}`);
    const [isoRaw, yrRaw, eqRaw, label, lowS, valS, highS, rdyS, confRaw, srcId, locator, retOn] = cols;
    const iso3 = (isoRaw ?? "").toUpperCase();
    const low = Number(lowS); const value = Number(valS); const high = Number(highS); const rdy = Number(rdyS);
    if (!iso3 || !srcId || !locator || !Number.isFinite(value) || low > value || value > high) {
      throw new Error(`row for ${iso3 || "unknown country"}: keep low <= best <= high and give a source and page reference`);
    }
    const eq = (EQUIPMENT_CLASSES.includes(eqRaw as AggregateEquipmentClassName) ? eqRaw : "MainBattleTank") as AggregateEquipmentClassName;
    const confidence = (CONFIDENCES.includes(confRaw as SourceConfidenceName) ? confRaw : "Likely") as SourceConfidenceName;
    const yr = Number(yrRaw) || fallbackYear;
    const prev = byIso.get(iso3) ?? { iso3, as_of_year: yr, entries: [] };
    byIso.set(iso3, {
      ...prev,
      entries: [
        ...prev.entries.filter((e) => e.equipment_class !== eq),
        {
          equipment_class: eq,
          platform_label: label || `${iso3} ${eq}`,
          inventory_count: { value, low, high, source_id: srcId, locator, retrieved_on: retOn || "2026-11-13", confidence, tier: "ANALYST_AUTHORED" },
          readiness_rate: { value: rdy, low: Math.max(0.05, +(rdy - 0.1).toFixed(2)), high: Math.min(1, +(rdy + 0.08).toFixed(2)), source_id: srcId, locator, retrieved_on: retOn || "2026-11-13", confidence, tier: "ANALYST_AUTHORED" },
        },
      ],
    });
  }
  return [...byIso.values()].map((inv) => JSON.stringify(inv));
}

export function TierAAndInjectsModal(p: TierAAndInjectsModalProps): React.JSX.Element | null {
  const [iso3, setIso3] = useState("POL");
  const [eqClass, setEqClass] = useState<AggregateEquipmentClassName>("MainBattleTank");
  const [label, setLabel] = useState("K2GF / M1A2 SEPv3 Armored Brigade");
  const [low, setLow] = useState(280);
  const [val, setVal] = useState(320);
  const [high, setHigh] = useState(360);
  const [rdy, setRdy] = useState(0.82);
  const [conf, setConf] = useState<SourceConfidenceName>("Likely");
  const [srcId, setSrcId] = useState("seminar_tier_a_citation_2025");
  const [locator, setLocator] = useState("Ministry of National Defence / Seminar Dossier Table 2");
  const [injCode, setInjCode] = useState<string>(INJECT_CODES[0]);
  const [injSide, setInjSide] = useState("SIDE_B");
  const [injReason, setInjReason] = useState("Turn 2: maritime logistics embargo");

  const dlgRef = useRef<HTMLDivElement | null>(null);
  useDialogFocusTrap(p.open, p.onClose, dlgRef);

  if (!p.open) return null;

  const appendGuidedEntry = (): void => {
    if (!srcId.trim() || !locator.trim() || low > val || val > high || rdy <= 0 || rdy > 1) {
      p.onStatusMsg("Not added: give a source and a page reference, keep low <= best <= high, and set readiness between 0 and 1.");
      return;
    }
    const entryObj: ForceInventoryDto = {
      iso3,
      as_of_year: p.asOfYear,
      entries: [{
        equipment_class: eqClass,
        platform_label: label.trim() || `${iso3} ${eqClass}`,
        inventory_count: { value: val, low, high, source_id: srcId.trim(), locator: locator.trim(), retrieved_on: "2026-11-13", confidence: conf, tier: "ANALYST_AUTHORED" },
        readiness_rate: { value: rdy, low: Math.max(0.05, +(rdy - 0.1).toFixed(2)), high: Math.min(1, +(rdy + 0.08).toFixed(2)), source_id: srcId.trim(), locator: locator.trim(), retrieved_on: "2026-11-13", confidence: conf, tier: "ANALYST_AUTHORED" },
      }],
    };
    p.onUpdateTierAList([...p.tierAList, JSON.stringify(entryObj)]);
    p.onStatusMsg(`Added your figure for ${iso3}: ${val} (range ${low} to ${high}). It applies from the next launch.`);
  };

  return (
    <div className="wg-modal-backdrop" onClick={p.onClose} role="presentation">
      <div ref={dlgRef} tabIndex={-1} className="wg-modal" role="dialog" aria-modal="true" aria-labelledby="wg-stage2-modal-hdr" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 780, maxHeight: "88vh", overflowY: "auto" }}>
        <div className="wg-sec-hdr">
          <h2 id="wg-stage2-modal-hdr" className="wg-brief-h">Injects and own data</h2>
          <button type="button" className="wg-btn-xs" onClick={p.onClose}>Close</button>
        </div>

        <section className="wg-box" aria-label="Your own cited force numbers">
          <div className="wg-sec-hdr">
            <span>1. Enter your own cited force numbers</span>
            <span className="wg-tag">{p.tierAList.length} in use</span>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl">
              <span>Country</span>
              <select className="wg-select" value={iso3} onChange={(e) => setIso3(e.target.value)}>
                {p.countries.map((c) => <option key={c.iso3} value={c.iso3}>{c.name} ({c.iso3})</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Equipment class</span>
              <select className="wg-select" value={eqClass} onChange={(e) => setEqClass(e.target.value as AggregateEquipmentClassName)}>
                {CLASS_OPTIONS.map((ec) => <option key={ec.id} value={ec.id}>{ec.label}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Confidence in the source</span>
              <select className="wg-select" value={conf} onChange={(e) => setConf(e.target.value as SourceConfidenceName)}>
                {CONFIDENCES.map((c) => <option key={c} value={c}>{c}</option>)}
              </select>
            </label>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl"><span>Count: low</span><input type="number" className="wg-select" value={low} onChange={(e) => setLow(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Count: best estimate</span><input type="number" className="wg-select" value={val} onChange={(e) => setVal(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Count: high</span><input type="number" className="wg-select" value={high} onChange={(e) => setHigh(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Readiness (0 to 1)</span><input type="number" step={0.02} min={0.05} max={1} className="wg-select" value={rdy} onChange={(e) => setRdy(Number(e.target.value))} /></label>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl"><span>Description</span><input type="text" className="wg-select" value={label} onChange={(e) => setLabel(e.target.value)} /></label>
            <label className="wg-lbl"><span>Source</span><input type="text" className="wg-select" value={srcId} onChange={(e) => setSrcId(e.target.value)} /></label>
            <label className="wg-lbl"><span>Page, table or web address</span><input type="text" className="wg-select" value={locator} onChange={(e) => setLocator(e.target.value)} /></label>
          </div>
          <div className="wg-btn-strip">
            <button type="button" className="wg-btn wg-btn-pri" onClick={appendGuidedEntry}>Add this figure</button>
            <button type="button" className="wg-btn" onClick={p.onDownloadCsvTemplate}>Download spreadsheet template</button>
            <label className="wg-btn" style={{ cursor: "pointer", textAlign: "center" }}>
              Import from spreadsheet (CSV)
              <input
                type="file"
                accept=".csv,text/csv"
                style={{ display: "none" }}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (!f) return;
                  void f.text().then((txt) => {
                    const parsed = parseTierACsvToJsonList(txt, p.asOfYear);
                    p.onUpdateTierAList([...p.tierAList, ...parsed]);
                    p.onStatusMsg(`Imported your figures for ${parsed.length} countries from ${f.name}.`);
                  }).catch((err) => p.onStatusMsg(`Import rejected: ${err instanceof Error ? err.message : String(err)}`));
                }}
              />
            </label>
            {p.tierAList.length > 0 ? <button type="button" className="wg-btn" onClick={() => p.onUpdateTierAList([])}>Remove my figures ({p.tierAList.length})</button> : null}
          </div>
        </section>

        <section className="wg-box" aria-label="Licensed datasets held on this machine">
          <div className="wg-sec-hdr">
            <span>2. Licensed datasets held on this machine</span>
            <button type="button" className="wg-btn-xs wg-btn-pri" onClick={p.onVerifyLocal}>Check local files</button>
          </div>
          {p.localStatus ? (
            <table className="wg-tbl">
              <caption>Licensed datasets in {p.localStatus.checked_directory}. Their contents never leave this machine or enter an export.</caption>
              <thead><tr><th scope="col">Dataset</th><th scope="col">Expected file</th><th scope="col">Status</th><th scope="col">Fingerprint, or where to obtain it</th></tr></thead>
              <tbody>
                {[...p.localStatus.status_items, ...(p.localStatus.extended_status_items ?? [])].map((it) => (
                  <tr key={it.dataset_id}>
                    <th scope="row">{it.dataset_id}</th>
                    <td><code>{it.expected_filename}</code></td>
                    <td>{it.present ? `Loaded, ${it.receipt?.imported_rows ?? 0} rows` : "Not found"}</td>
                    <td>{it.receipt ? <code>{it.receipt.sha256_hex.slice(0, 12)}</code> : it.official_download_url}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <div className="wg-muted">Place licensed files (cow_nmc.csv, sipri_milex.csv, atop_alliances.csv) in the data/local folder, then press Check local files.</div>
          )}
        </section>

        <section className="wg-box" aria-label="White Cell injects">
          <div className="wg-sec-hdr">
            <span>3. White Cell injects</span>
            <span className="wg-tag">White Cell only</span>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl">
              <span>Inject</span>
              <select className="wg-select" value={injCode} onChange={(e) => setInjCode(e.target.value)}>
                {INJECT_CODES.map((ic) => <option key={ic} value={ic}>{plainLabel(ic)}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Applies to</span>
              <select className="wg-select" value={injSide} onChange={(e) => setInjSide(e.target.value)}>
                <option value="SIDE_A">Side A</option>
                <option value="SIDE_B">Side B</option>
              </select>
            </label>
            <label className="wg-lbl">
              <span>Reason (recorded in the ledger)</span>
              <input type="text" className="wg-select" value={injReason} onChange={(e) => setInjReason(e.target.value)} />
            </label>
          </div>
          <button type="button" className="wg-btn wg-btn-warn" disabled={p.role !== "WhiteCellAdjudicator"} onClick={() => p.onApplyInject(injCode, injSide, injReason)}>
            Apply inject
          </button>
        </section>
      </div>
    </div>
  );
}
