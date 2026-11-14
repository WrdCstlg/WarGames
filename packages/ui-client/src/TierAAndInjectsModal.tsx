import React, { useEffect, useState } from "react";
import type { AggregateEquipmentClassName, CountryProfileDto, ForceInventoryDto, SourceConfidenceName } from "@polemos/schemas";
import { EQUIPMENT_CLASSES, type VerifyLocalSourcesRespDto } from "./coalitionApi.js";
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

export function parseTierACsvToJsonList(csvText: string, fallbackYear: number): string[] {
  const lines = csvText.split(/\r?\n/).map((l) => l.trim()).filter((l) => l.length > 0 && !l.startsWith("#"));
  if (lines.length < 2) throw new Error("CSV requires header plus at least 1 data row");
  const byIso = new Map<string, ForceInventoryDto>();
  for (const rawLine of lines.slice(1)) {
    const cols = rawLine.split(",").map((c) => c.trim().replace(/^"|"$/g, ""));
    if (cols.length < 12) throw new Error(`Expected 12 CSV columns, got ${cols.length}`);
    const [isoRaw, yrRaw, eqRaw, label, lowS, valS, highS, rdyS, confRaw, srcId, locator, retOn] = cols;
    const iso3 = (isoRaw ?? "").toUpperCase();
    const low = Number(lowS); const value = Number(valS); const high = Number(highS); const rdy = Number(rdyS);
    if (!iso3 || !srcId || !locator || !Number.isFinite(value) || low > value || value > high) {
      throw new Error(`GWS-5 validation failed on row for ${iso3 || "unknown"}: verify low <= value <= high and citations`);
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
  const [injReason, setInjReason] = useState("Seminar Turn 2 maritime logistics embargo inject");

  useEffect(() => {
    if (!p.open) return undefined;
    const onKey = (ev: KeyboardEvent) => { if (ev.key === "Escape") p.onClose(); };
    globalThis.addEventListener("keydown", onKey);
    return () => globalThis.removeEventListener("keydown", onKey);
  }, [p.open, p.onClose]);

  if (!p.open) return null;

  const appendGuidedEntry = (): void => {
    if (!srcId.trim() || !locator.trim() || low > val || val > high || rdy <= 0 || rdy > 1) {
      p.onStatusMsg("GWS-5 check: require non-empty source_id/locator, low <= value <= high, and readiness in (0, 1].");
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
    p.onStatusMsg(`Added cited Tier A ${eqClass} inventory override for ${iso3} (${val} hulls, [${low}..${high}]).`);
  };

  return (
    <div className="wg-modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="wg-stage2-modal-hdr">
      <div className="wg-modal" style={{ maxWidth: 780, maxHeight: "88vh", overflowY: "auto" }}>
        <div className="wg-sec-hdr">
          <span id="wg-stage2-modal-hdr">STAGE 2 // GUIDED TIER A BUILDER, CSV IMPORT, TIER L VERIFIER &amp; INJECTS</span>
          <button type="button" className="wg-btn-xs" onClick={p.onClose}>CLOSE [ESC]</button>
        </div>

        <section className="wg-box" aria-label="Guided Tier A Inventory Entry">
          <div className="wg-sec-hdr">
            <span>1. GUIDED TIER A CITED INVENTORY BUILDER &amp; CSV IMPORT (GWS-5)</span>
            <span className="wg-tag">{p.tierAList.length} ACTIVE PAYLOADS</span>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl">
              <span>State (ISO-3)</span>
              <select className="wg-select" value={iso3} onChange={(e) => setIso3(e.target.value)}>
                {p.countries.map((c) => <option key={c.iso3} value={c.iso3}>{c.iso3} - {c.name}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Aggregate Equipment Class</span>
              <select className="wg-select" value={eqClass} onChange={(e) => setEqClass(e.target.value as AggregateEquipmentClassName)}>
                {EQUIPMENT_CLASSES.map((ec) => <option key={ec} value={ec}>{ec}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Confidence</span>
              <select className="wg-select" value={conf} onChange={(e) => setConf(e.target.value as SourceConfidenceName)}>
                {CONFIDENCES.map((c) => <option key={c} value={c}>{c}</option>)}
              </select>
            </label>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl"><span>Count Low</span><input type="number" className="wg-select" value={low} onChange={(e) => setLow(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Count Best</span><input type="number" className="wg-select" value={val} onChange={(e) => setVal(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Count High</span><input type="number" className="wg-select" value={high} onChange={(e) => setHigh(Number(e.target.value))} /></label>
            <label className="wg-lbl"><span>Readiness (0-1)</span><input type="number" step={0.02} min={0.05} max={1} className="wg-select" value={rdy} onChange={(e) => setRdy(Number(e.target.value))} /></label>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl"><span>Platform Label</span><input type="text" className="wg-select" value={label} onChange={(e) => setLabel(e.target.value)} /></label>
            <label className="wg-lbl"><span>Source ID</span><input type="text" className="wg-select" value={srcId} onChange={(e) => setSrcId(e.target.value)} /></label>
            <label className="wg-lbl"><span>Page / Table / URL Locator</span><input type="text" className="wg-select" value={locator} onChange={(e) => setLocator(e.target.value)} /></label>
          </div>
          <div className="wg-btn-strip">
            <button type="button" className="wg-btn wg-btn-pri" onClick={appendGuidedEntry}>+ ADD CITED TIER A ENTRY</button>
            <button type="button" className="wg-btn" onClick={p.onDownloadCsvTemplate}>DOWNLOAD TIER A CSV TEMPLATE</button>
            <label className="wg-btn" style={{ cursor: "pointer", textAlign: "center" }}>
              IMPORT TIER A CSV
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
                    p.onStatusMsg(`Imported ${parsed.length} cited country ForceInventory records from ${f.name}`);
                  }).catch((err) => p.onStatusMsg(`CSV rejected: ${err instanceof Error ? err.message : String(err)}`));
                }}
              />
            </label>
            {p.tierAList.length > 0 ? <button type="button" className="wg-btn" onClick={() => p.onUpdateTierAList([])}>CLEAR TIER A ({p.tierAList.length})</button> : null}
          </div>
        </section>

        <section className="wg-box" aria-label="Tier L Local Dataset Receipt Verification">
          <div className="wg-sec-hdr">
            <span>2. TIER L LOCAL IMPORT VERIFIER (DATA/LOCAL/ -- ZERO RAW ROW LEAKAGE PER GWS-2)</span>
            <button type="button" className="wg-btn-xs wg-btn-pri" onClick={p.onVerifyLocal}>VERIFY LOCAL FILES</button>
          </div>
          {p.localStatus ? (
            <table className="wg-tbl">
              <caption>Local non-redistributable dataset status in {p.localStatus.checked_directory}</caption>
              <thead><tr><th scope="col">Dataset</th><th scope="col">Expected File</th><th scope="col">Status</th><th scope="col">SHA-256 Receipt / Official Source URL</th></tr></thead>
              <tbody>
                {[...p.localStatus.status_items, ...(p.localStatus.extended_status_items ?? [])].map((it) => (
                  <tr key={it.dataset_id}>
                    <td><strong>{it.dataset_id}</strong></td>
                    <td><code>{it.expected_filename}</code></td>
                    <td>{it.present ? `[LOADED: ${it.receipt?.imported_rows ?? 0} rows]` : "[NOT IN DATA/LOCAL]"}</td>
                    <td>{it.receipt ? <code>{it.receipt.sha256_hex.slice(0, 20)}...</code> : it.official_download_url}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <div className="wg-muted">Place subscriber/academic CSVs (cow_nmc.csv, sipri_milex.csv, atop_alliances.csv) in data/local/ and click VERIFY LOCAL FILES.</div>
          )}
        </section>

        <section className="wg-box" aria-label="UC-4 White-Cell Classroom Seminar Injects">
          <div className="wg-sec-hdr">
            <span>3. UC-4 // WHITE-CELL CLASSROOM SEMINAR INJECTS</span>
            <span className="wg-tag">{p.role}</span>
          </div>
          <div className="wg-mode-row">
            <label className="wg-lbl">
              <span>Classroom Inject</span>
              <select className="wg-select" value={injCode} onChange={(e) => setInjCode(e.target.value)}>
                {INJECT_CODES.map((ic) => <option key={ic} value={ic}>{ic}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>Target Coalition</span>
              <select className="wg-select" value={injSide} onChange={(e) => setInjSide(e.target.value)}>
                <option value="SIDE_A">SIDE_A</option>
                <option value="SIDE_B">SIDE_B</option>
              </select>
            </label>
            <label className="wg-lbl">
              <span>Instructor Rationale</span>
              <input type="text" className="wg-select" value={injReason} onChange={(e) => setInjReason(e.target.value)} />
            </label>
          </div>
          <button type="button" className="wg-btn wg-btn-warn" disabled={p.role !== "WhiteCellAdjudicator"} onClick={() => p.onApplyInject(injCode, injSide, injReason)}>
            APPLY SEMINAR INJECT (WHITE CELL ONLY)
          </button>
        </section>
      </div>
    </div>
  );
}
