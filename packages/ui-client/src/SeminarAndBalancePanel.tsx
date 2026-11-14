import React, { useState } from "react";
import type { SourcedValueDto } from "@polemos/schemas";
import type {
  AssumptionLedgerEntryDto,
  CoalitionRunRecordDto,
  CountryBalanceRowDto,
  CountryDetailRespDto,
  OpenIndexWeightsDto,
  ReplicationVerifyRespDto,
  SourcesCatalogRespDto,
} from "./coalitionApi.js";
import type { InspectedSourceItem } from "./SourceDrawerModal.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface SeminarAndBalancePanelProps {
  readonly role: SessionRoleName;
  readonly weights: OpenIndexWeightsDto;
  readonly balanceRows: readonly CountryBalanceRowDto[];
  readonly selectedIso3Set: ReadonlySet<string>;
  readonly detail: CountryDetailRespDto | null;
  readonly sources: SourcesCatalogRespDto | null;
  readonly ledger: readonly AssumptionLedgerEntryDto[];
  readonly run: CoalitionRunRecordDto | null;
  readonly repVerify: ReplicationVerifyRespDto | null;
  readonly onWeightsChange: (next: OpenIndexWeightsDto) => void;
  readonly onOpenSource: (item: InspectedSourceItem) => void;
  readonly onOpenGuidedModal: () => void;
  readonly onSubmitRflex: (scope: string, val: number, rationale: string) => void;
  readonly onExportAar: () => void;
  readonly onExportCsv: () => void;
  readonly onExportSweepCsv: () => void;
  readonly onExportRepPkg: () => void;
  readonly onVerifyReplay: () => void;
}

type RightTab = "BALANCE" | "OSINT" | "SEMINAR";

export function SeminarAndBalancePanel(p: SeminarAndBalancePanelProps): React.JSX.Element {
  const [tab, setTab] = useState<RightTab>("BALANCE");
  const [rflexScope, setRflexScope] = useState("SIDE_A_READINESS");
  const [rflexVal, setRflexVal] = useState(0.9);
  const [rflexReason, setRflexReason] = useState("Seminar logistics friction inject (RAND RFLEX logged override)");

  const rowsShown = p.balanceRows.filter((r) => p.selectedIso3Set.size === 0 || p.selectedIso3Set.has(r.iso3)).slice(0, 14);
  const prof = p.detail?.profile ?? null;
  const srcBtn = (label: string, v: SourcedValueDto | undefined, unitHint?: string) =>
    v ? (
      <button
        type="button"
        className="wg-src-btn"
        onClick={() => p.onOpenSource({ label, unitHint, value: v, competing: prof?.competing_estimates })}
      >
        {v.value.toLocaleString()} [{v.tier}]
      </button>
    ) : (
      <span>N/A</span>
    );

  return (
    <aside className="wg-side wg-side-right" aria-label="Static Balance, Country OSINT, and White-Cell Seminar Controls">
      <div className="wg-tabs3" role="tablist" aria-label="Analytical and Seminar Subpanels">
        <button role="tab" aria-selected={tab === "BALANCE"} type="button" className={tab === "BALANCE" ? "wg-tab wg-tab-on" : "wg-tab"} onClick={() => setTab("BALANCE")}>
          BALANCE (UC-1)
        </button>
        <button role="tab" aria-selected={tab === "OSINT"} type="button" className={tab === "OSINT" ? "wg-tab wg-tab-on" : "wg-tab"} onClick={() => setTab("OSINT")}>
          COUNTRY OSINT
        </button>
        <button role="tab" aria-selected={tab === "SEMINAR"} type="button" className={tab === "SEMINAR" ? "wg-tab wg-tab-on" : "wg-tab"} onClick={() => setTab("SEMINAR")}>
          RFLEX &amp; REPL
        </button>
      </div>

      {tab === "BALANCE" ? (
        <div className="wg-scroll">
          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>OPEN COMPOSITE WEIGHTS (TRANSPARENT)</span>
            </div>
            <div className="wg-muted">
              Unlike unpublished commercial rankings (GFP CITE_ONLY per D-020), every weight below is user-controlled and auditable alongside COW CINC (Singer et al. 1972) and Tellis (RAND MR-1110) 3-realm scores.
            </div>
            <div className="wg-mode-row">
              <label className="wg-lbl">
                <span>GDP ({p.weights.gdp_weight.toFixed(2)})</span>
                <input type="range" min={0} max={1} step={0.05} value={p.weights.gdp_weight} onChange={(e) => p.onWeightsChange({ ...p.weights, gdp_weight: Number(e.target.value) })} />
              </label>
              <label className="wg-lbl">
                <span>Personnel ({p.weights.personnel_weight.toFixed(2)})</span>
                <input type="range" min={0} max={1} step={0.05} value={p.weights.personnel_weight} onChange={(e) => p.onWeightsChange({ ...p.weights, personnel_weight: Number(e.target.value) })} />
              </label>
              <label className="wg-lbl">
                <span>MilEx ({p.weights.expenditure_weight.toFixed(2)})</span>
                <input type="range" min={0} max={1} step={0.05} value={p.weights.expenditure_weight} onChange={(e) => p.onWeightsChange({ ...p.weights, expenditure_weight: Number(e.target.value) })} />
              </label>
              <label className="wg-lbl">
                <span>Readiness ({p.weights.readiness_weight.toFixed(2)})</span>
                <input type="range" min={0} max={1} step={0.05} value={p.weights.readiness_weight} onChange={(e) => p.onWeightsChange({ ...p.weights, readiness_weight: Number(e.target.value) })} />
              </label>
            </div>
          </div>

          <table className="wg-tbl">
            <caption>Static capability comparison across CINC/proxy share, Tellis 3 realms, and Open Index</caption>
            <thead>
              <tr>
                <th scope="col">ISO</th>
                <th scope="col">CINC/Shr</th>
                <th scope="col">Res/Perf/Mil</th>
                <th scope="col">OpenIdx</th>
              </tr>
            </thead>
            <tbody>
              {rowsShown.map((r) => (
                <tr key={r.iso3}>
                  <td><strong>{r.iso3}</strong></td>
                  <td>{(r.cinc_or_proxy_share * 100).toFixed(2)}%</td>
                  <td>{r.tellis_resources_score.toFixed(2)}/{r.tellis_performance_score.toFixed(2)}/{r.tellis_military_score.toFixed(2)}</td>
                  <td><strong>{r.open_composite_score.toFixed(3)}</strong></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : null}

      {tab === "OSINT" ? (
        <div className="wg-scroll">
          {!prof || !p.detail ? (
            <div className="wg-empty">Select OSINT on any country in the roster to inspect cited SourcedValue records.</div>
          ) : (
            <>
              <div className="wg-box">
                <div className="wg-sec-hdr">
                  <span>{prof.iso3} // {prof.name} ({prof.as_of_year})</span>
                  <span className="wg-tag">[{prof.deterrence_posture.posture}]</span>
                </div>
                <div className="wg-muted">Click any metric below to open its full SourcedValue citation and interval (GWS-5):</div>
                <div className="wg-kv"><span>Population:</span> {srcBtn(`${prof.iso3} Population`, prof.national_resources.population, "persons")}</div>
                <div className="wg-kv"><span>GDP (USD):</span> {srcBtn(`${prof.iso3} GDP`, prof.national_resources.gdp_usd, "USD")}</div>
                <div className="wg-kv"><span>Active Personnel:</span> {srcBtn(`${prof.iso3} Active Personnel`, prof.military_capability.active_personnel, "troops")}</div>
                <div className="wg-kv"><span>MilEx (% GDP):</span> {srcBtn(`${prof.iso3} MilEx % GDP`, prof.military_capability.military_expenditure_pct_gdp, "%")}</div>
                <div className="wg-kv"><span>C2 Readiness:</span> {srcBtn(`${prof.iso3} C2 Readiness`, prof.national_performance.c2_readiness_index)}</div>
                <div className="wg-kv"><span>Existential Threshold:</span> {srcBtn(`${prof.iso3} Existential Threshold`, prof.deterrence_posture.existential_threat_threshold, "loss ratio")}</div>
              </div>

              <table className="wg-tbl">
                <caption>{prof.iso3} 16-class conventional equipment inventory (click count for source)</caption>
                <thead>
                  <tr>
                    <th scope="col">Class / Platform</th>
                    <th scope="col">Count [Tier]</th>
                    <th scope="col">Rdy</th>
                  </tr>
                </thead>
                <tbody>
                  {p.detail.inventory.entries.map((e) => (
                    <tr key={e.equipment_class}>
                      <td title={e.platform_label}>{e.equipment_class}</td>
                      <td>{srcBtn(`${prof.iso3} ${e.equipment_class}`, e.inventory_count, "hulls/airframes")}</td>
                      <td>{(e.readiness_rate.value * 100).toFixed(0)}%</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
        </div>
      ) : null}

      {tab === "SEMINAR" ? (
        <div className="wg-scroll">
          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>UC-4 // WHITE-CELL RFLEX &amp; INJECTS</span>
              <span className="wg-tag">{p.role}</span>
            </div>
            <div className="wg-muted">Anonymous team roles only; zero student PII stored (D-021 / GWS-9).</div>
            <button type="button" className="wg-btn wg-btn-pri" onClick={p.onOpenGuidedModal}>
              OPEN CLASSROOM INJECTS &amp; TIER L VERIFIER
            </button>
            <label className="wg-lbl">
              <span>Target Parameter</span>
              <select className="wg-select" value={rflexScope} onChange={(e) => setRflexScope(e.target.value)}>
                <option value="SIDE_A_READINESS">SIDE_A_READINESS</option>
                <option value="SIDE_B_READINESS">SIDE_B_READINESS</option>
                <option value="SIDE_A_EXISTENTIAL_THRESHOLD">SIDE_A_EXISTENTIAL_THRESHOLD</option>
                <option value="SIDE_B_EXISTENTIAL_THRESHOLD">SIDE_B_EXISTENTIAL_THRESHOLD</option>
              </select>
            </label>
            <label className="wg-lbl">
              <span>Override Scalar Value</span>
              <input type="number" step={0.05} min={0.1} max={2.0} className="wg-select" value={rflexVal} onChange={(e) => setRflexVal(Number(e.target.value))} />
            </label>
            <label className="wg-lbl">
              <span>Instructor Adjudication Rationale</span>
              <input type="text" className="wg-select" value={rflexReason} onChange={(e) => setRflexReason(e.target.value)} />
            </label>
            <button type="button" className="wg-btn wg-btn-warn" disabled={p.role !== "WhiteCellAdjudicator"} onClick={() => p.onSubmitRflex(rflexScope, rflexVal, rflexReason)}>
              LOG RFLEX OVERRIDE (WHITE CELL)
            </button>
          </div>

          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>UC-1..UC-5 // EXPORTS &amp; BIT-EXACT REPLICATION</span>
            </div>
            <button type="button" className="wg-btn" onClick={p.onExportCsv}>EXPORT BALANCE CSV (UC-1)</button>
            <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportSweepCsv}>EXPORT MC SWEEP &amp; TORNADO CSV (UC-2/3)</button>
            <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportAar}>EXPORT SEMINAR AAR (.MD, UC-4)</button>
            <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportRepPkg}>EXPORT REPLICATION PACKAGE (.JSON, UC-5)</button>
            <button type="button" className="wg-btn wg-btn-pri" disabled={!p.run || p.role === "GreenNeutral"} onClick={p.onVerifyReplay}>
              VERIFY BIT-IDENTICAL REPLAY (SHA-256)
            </button>
            {p.repVerify ? (
              <div className={p.repVerify.bit_identical ? "wg-range-ok" : "wg-range-out"}>
                REPLAY {p.repVerify.bit_identical ? "BIT-IDENTICAL PASS" : "MISMATCH"}: <code>{p.repVerify.reproduced_final_state_sha256.slice(0, 20)}...</code>
              </div>
            ) : null}
          </div>

          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>ASSUMPTION LEDGER ({p.ledger.length}) &amp; SOURCES ({p.sources?.manifest.datasets.length ?? 0})</span>
            </div>
            {p.ledger.slice(-5).map((e) => (
              <div key={e.entry_id} className="wg-muted">
                <strong>{e.entry_id}</strong> [{e.category}] {e.summary}
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </aside>
  );
}
