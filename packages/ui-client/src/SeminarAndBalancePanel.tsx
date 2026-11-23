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
import { plainLabel } from "./staffBriefModel.js";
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
  /** Offered only by hosts that implement them; the Command Center keeps these in its right rail. */
  readonly onExportSweepCsv?: () => void;
  readonly onExportRepPkg?: () => void;
  readonly onVerifyReplay?: () => void;
}

type RightTab = "BALANCE" | "OSINT" | "SEMINAR";
const TABS: readonly (readonly [RightTab, string])[] = [
  ["BALANCE", "Force balance"], ["OSINT", "Country data"], ["SEMINAR", "Adjudication and ledger"],
];
const WEIGHTS: readonly (readonly [keyof OpenIndexWeightsDto, string])[] = [
  ["gdp_weight", "GDP"], ["personnel_weight", "Personnel"], ["expenditure_weight", "Defence spending"], ["readiness_weight", "Readiness"],
];
const ADJUDICATION_TARGETS = ["SIDE_A_READINESS", "SIDE_B_READINESS", "SIDE_A_EXISTENTIAL_THRESHOLD", "SIDE_B_EXISTENTIAL_THRESHOLD"];

export function SeminarAndBalancePanel(p: SeminarAndBalancePanelProps): React.JSX.Element {
  const [tab, setTab] = useState<RightTab>("BALANCE");
  const [tierFilter, setTierFilter] = useState<"ALL" | "PRIOR" | "EMPIRICAL">("ALL");
  const [rflexScope, setRflexScope] = useState("SIDE_A_READINESS");
  const [rflexVal, setRflexVal] = useState(0.9);
  const [rflexReason, setRflexReason] = useState("Logistics friction: sealift delay");

  const rowsShown = p.balanceRows.filter((r) => p.selectedIso3Set.size === 0 || p.selectedIso3Set.has(r.iso3)).slice(0, 14);
  const prof = p.detail?.profile ?? null;
  const white = p.role === "WhiteCellAdjudicator";
  const showVal = (v: SourcedValueDto | undefined) =>
    v !== undefined && (tierFilter === "ALL" || (v.tier === "MODEL_PRIOR") === (tierFilter === "PRIOR"));
  const osintFields: ReadonlyArray<readonly [string, string, SourcedValueDto | undefined, string?]> = prof ? [
    ["Population:", `${prof.iso3} Population`, prof.national_resources.population, "persons"],
    ["GDP (USD):", `${prof.iso3} GDP`, prof.national_resources.gdp_usd, "USD"],
    ["Active personnel:", `${prof.iso3} Active Personnel`, prof.military_capability.active_personnel, "troops"],
    ["Defence spending (% of GDP):", `${prof.iso3} MilEx % GDP`, prof.military_capability.military_expenditure_pct_gdp, "%"],
    ["Mobilisation capacity:", `${prof.iso3} Mobilisation`, prof.national_performance.mobilization_capacity],
    ["Command and control readiness:", `${prof.iso3} C2 Readiness`, prof.national_performance.c2_readiness_index],
    ["Existential threshold:", `${prof.iso3} Existential Threshold`, prof.deterrence_posture.existential_threat_threshold, "loss ratio"],
  ] : [];
  const srcBtn = (label: string, v: SourcedValueDto | undefined, unitHint?: string) =>
    v ? (
      <button
        type="button"
        className="wg-src-btn"
        onClick={() => p.onOpenSource({ label, unitHint, value: v, competing: prof?.competing_estimates })}
      >
        {v.value.toLocaleString()} ({v.tier === "MODEL_PRIOR" ? "Model prior" : plainLabel(v.tier)})
      </button>
    ) : (
      <span>Not available</span>
    );

  return (
    <aside className="wg-side wg-side-right" aria-label="Force balance, country data and White Cell adjudication">
      <div className="wg-tabs3" role="tablist" aria-label="Data views">
        {TABS.map(([id, label]) => (
          <button key={id} role="tab" aria-selected={tab === id} type="button" className={tab === id ? "wg-tab wg-tab-on" : "wg-tab"} onClick={() => setTab(id)}>
            {label}
          </button>
        ))}
      </div>

      {tab === "BALANCE" ? (
        <div className="wg-scroll">
          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>Composite index weights</span>
            </div>
            <div className="wg-muted">
              Each weight is yours to set, so you can see how far a ranking depends on the weighting. The index is shown beside each country's share of total capability and its resources, performance and military scores.
            </div>
            <div className="wg-mode-row">
              {WEIGHTS.map(([key, label]) => (
                <label key={key} className="wg-lbl">
                  <span>{label} ({p.weights[key].toFixed(2)})</span>
                  <input type="range" min={0} max={1} step={0.05} value={p.weights[key]} onChange={(e) => p.onWeightsChange({ ...p.weights, [key]: Number(e.target.value) })} />
                </label>
              ))}
            </div>
          </div>

          <table className="wg-tbl">
            <caption>Static capability of the countries in play, before any fighting is simulated</caption>
            <thead>
              <tr>
                <th scope="col">Country</th>
                <th scope="col">Share of total capability</th>
                <th scope="col">Resources / performance / military</th>
                <th scope="col">Composite index</th>
              </tr>
            </thead>
            <tbody>
              {rowsShown.map((r) => (
                <tr key={r.iso3}>
                  <th scope="row">{r.name}</th>
                  <td>{(r.cinc_or_proxy_share * 100).toFixed(2)}%</td>
                  <td>{r.tellis_resources_score.toFixed(2)} / {r.tellis_performance_score.toFixed(2)} / {r.tellis_military_score.toFixed(2)}</td>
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
            <div className="wg-empty">Select a country in the roster to see its cited figures.</div>
          ) : (
            <>
              <div className="wg-box">
                <div className="wg-sec-hdr">
                  <span>{prof.name} ({prof.as_of_year} data)</span>
                  <span className="wg-tag">{plainLabel(prof.deterrence_posture.posture)}</span>
                </div>
                <div className="wg-controls" style={{ justifyContent: "space-between" }}>
                  <span className="wg-muted">Select any figure to see its source, date and range.</span>
                  <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Filter by provenance tier">
                    {(["ALL", "PRIOR", "EMPIRICAL"] as const).map((f) => (
                      <button key={f} type="button" aria-pressed={tierFilter === f} className={tierFilter === f ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => setTierFilter(f)}>
                        {f === "ALL" ? "All" : f === "PRIOR" ? "Model priors" : "Empirical"}
                      </button>
                    ))}
                  </div>
                </div>
                {osintFields.filter(([, , v]) => showVal(v)).map(([lbl, key, v, u]) => (
                  <div key={key} className="wg-kv"><span>{lbl}</span> {srcBtn(key, v, u)}</div>
                ))}
              </div>

              <table className="wg-tbl">
                <caption>{prof.name} conventional equipment inventory. Select a count to see its source.</caption>
                <thead>
                  <tr>
                    <th scope="col">Equipment</th>
                    <th scope="col">Count (data tier)</th>
                    <th scope="col">Ready</th>
                  </tr>
                </thead>
                <tbody>
                  {p.detail.inventory.entries.map((e) => (
                    <tr key={e.equipment_class}>
                      <th scope="row">{e.platform_label}</th>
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
              <span>White Cell adjudication</span>
              <span className="wg-tag">White Cell only</span>
            </div>
            <div className="wg-muted">Cells are anonymous. No personal data is stored. Every change is recorded in the ledger with its reason.</div>
            <button type="button" className="wg-btn wg-btn-pri" onClick={p.onOpenGuidedModal}>
              Open injects and own data
            </button>
            <label className="wg-lbl">
              <span>What to change</span>
              <select className="wg-select" value={rflexScope} onChange={(e) => setRflexScope(e.target.value)}>
                {ADJUDICATION_TARGETS.map((t) => <option key={t} value={t}>{plainLabel(t)}</option>)}
              </select>
            </label>
            <label className="wg-lbl">
              <span>New value</span>
              <input type="number" step={0.05} min={0.1} max={2.0} className="wg-select" value={rflexVal} onChange={(e) => setRflexVal(Number(e.target.value))} />
            </label>
            <label className="wg-lbl">
              <span>Reason (recorded in the ledger)</span>
              <input type="text" className="wg-select" value={rflexReason} onChange={(e) => setRflexReason(e.target.value)} />
            </label>
            <button type="button" className="wg-btn wg-btn-warn" disabled={p.role !== "WhiteCellAdjudicator"} onClick={() => p.onSubmitRflex(rflexScope, rflexVal, rflexReason)}>
              Record adjudication
            </button>
          </div>

          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>Exports</span>
            </div>
            <button type="button" className="wg-btn" onClick={p.onExportCsv}>Force balance table (CSV)</button>
            <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportAar}>After-action report</button>
            {p.onExportSweepCsv && <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportSweepCsv}>Results data (CSV)</button>}
            {white && p.onExportRepPkg && <button type="button" className="wg-btn" disabled={!p.run} onClick={p.onExportRepPkg}>Replication package</button>}
            {white && p.onVerifyReplay && (
              <button type="button" className="wg-btn wg-btn-pri" disabled={!p.run} onClick={p.onVerifyReplay}>
                Verify reproducibility
              </button>
            )}
            {p.onVerifyReplay && p.repVerify ? (
              <div className={p.repVerify.bit_identical ? "wg-range-ok" : "wg-range-out"}>
                {p.repVerify.bit_identical ? "Reproduced exactly" : "Did not reproduce"}: fingerprint <code>{p.repVerify.reproduced_final_state_sha256.slice(0, 12)}</code>
                {p.repVerify.snapshot_sha256_matched !== undefined ? (p.repVerify.snapshot_sha256_matched ? " (snapshot matched)" : " (snapshot differs)") : ""}
              </div>
            ) : null}
          </div>

          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>Assumption ledger ({p.ledger.length} entries), {p.sources?.manifest.datasets.length ?? 0} data sources</span>
            </div>
            {p.ledger.slice(-5).map((e) => (
              <div key={e.entry_id} className="wg-muted">
                <strong>{plainLabel(e.category)}:</strong> {e.summary}
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </aside>
  );
}
