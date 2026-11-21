import React, { useState } from "react";
import type { ServiceBranchKindName, SessionPurposeKindName } from "@polemos/schemas";
import { HORIZON_HOUR_PRESETS, SESSION_PURPOSES, type CountryDetailRespDto } from "./coalitionApi.js";
import type { BranchAutoLocks } from "./CommandSetupRail.js";
import { DOCTRINE_PRESETS, SERVICE_BRANCH_CATALOG, type DoctrinePreset } from "./forceBranchCatalog.js";
import { fmtHPlus } from "./staffBriefModel.js";
import type { ForceShareMap } from "./StepForcesPanel.js";
import { STEP_SECONDS } from "./wargameClient.js";

export interface CommandBranchesAndParamsProps {
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly detailsByIso3: ReadonlyMap<string, CountryDetailRespDto>;
  readonly sideAShares: ForceShareMap;
  readonly sideBShares: ForceShareMap;
  readonly autoBranches: BranchAutoLocks;
  readonly autoRunParams: boolean;
  readonly rationaleBullets: readonly string[];
  readonly horizonTicks: number;
  readonly horizonHours: number;
  readonly mcRuns: number;
  readonly masterSeed: number;
  readonly extendedUmbrella: boolean;
  readonly purpose: SessionPurposeKindName;
  readonly onToggleBranchAuto: (br: ServiceBranchKindName) => void;
  readonly onSetBranchShare: (side: "A" | "B", br: ServiceBranchKindName, share: number) => void;
  readonly onApplyDoctrine: (dp: DoctrinePreset) => void;
  readonly onOpenForcesModal: () => void;
  readonly onToggleAutoRunParams: () => void;
  readonly onHorizonTicksChange: (n: number) => void;
  readonly onHorizonHoursChange: (h: number) => void;
  readonly onMcRunsChange: (n: number) => void;
  readonly onMasterSeedChange: (n: number) => void;
  readonly onExtendedUmbrellaChange: (b: boolean) => void;
  readonly onPurposeChange: (p: SessionPurposeKindName) => void;
}

export function CommandBranchesAndParamsBox(p: CommandBranchesAndParamsProps): React.JSX.Element {
  const [forcesOpen, setForcesOpen] = useState(false);
  const [paramsOpen, setParamsOpen] = useState(false);
  const allBranchesAuto = Object.values(p.autoBranches).every(Boolean);
  const windowEnd = fmtHPlus(p.horizonTicks * STEP_SECONDS);

  const branchStats = (bId: ServiceBranchKindName) => {
    const b = SERVICE_BRANCH_CATALOG.find((x) => x.id === bId)!;
    let uA = 0, uB = 0, sA = 0, sB = 0;
    for (const cl of b.classes) {
      sA += p.sideAShares[cl.id];
      sB += p.sideBShares[cl.id];
      for (const iso of p.sideA) {
        const e = p.detailsByIso3.get(iso)?.inventory.entries.find((x) => x.equipment_class === cl.id);
        if (e) uA += Math.floor(Math.floor(e.inventory_count.value * e.readiness_rate.value) * p.sideAShares[cl.id]);
      }
      for (const iso of p.sideB) {
        const e = p.detailsByIso3.get(iso)?.inventory.entries.find((x) => x.equipment_class === cl.id);
        if (e) uB += Math.floor(Math.floor(e.inventory_count.value * e.readiness_rate.value) * p.sideBShares[cl.id]);
      }
    }
    return { uA, uB, avgA: sA / b.classes.length, avgB: sB / b.classes.length };
  };

  return (
    <>
      <section className="wg-box" aria-label="Forces committed">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Forces committed</span>
          <div className="wg-controls">
            <span className={allBranchesAuto ? "wg-status-auto" : "wg-status-edited"}>
              {allBranchesAuto ? "Auto: sized to sealift" : "Custom shares"}
            </span>
            <button type="button" className="wg-btn-xs" aria-expanded={forcesOpen} onClick={() => setForcesOpen((v) => !v)}>
              {forcesOpen ? "Hide sliders" : "Adjust"}
            </button>
          </div>
        </div>
        <div className="wg-btn-strip" style={{ marginTop: 0 }} role="group" aria-label="Branch auto-select locks">
          {SERVICE_BRANCH_CATALOG.map((b) => {
            const isAuto = p.autoBranches[b.id];
            return (
              <button
                key={b.id} type="button" aria-pressed={isAuto}
                className={isAuto ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"}
                onClick={() => p.onToggleBranchAuto(b.id)}
              >
                {b.shortTitle}: {isAuto ? "Auto" : "Manual"}
              </button>
            );
          })}
        </div>
        {forcesOpen && (
          <div className="wg-disclosure-body">
            <div className="wg-controls" style={{ justifyContent: "space-between" }}>
              <select
                aria-label="Apply Force Doctrine Preset" className="wg-select-sm" value=""
                onChange={(e) => { const dp = DOCTRINE_PRESETS.find((d) => d.id === e.target.value); if (dp) p.onApplyDoctrine(dp); }}
              >
                <option value="">Apply force doctrine preset...</option>
                {DOCTRINE_PRESETS.map((dp) => <option key={dp.id} value={dp.id}>{dp.label}</option>)}
              </select>
              <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenForcesModal}>All 20 equipment classes...</button>
            </div>
            {SERVICE_BRANCH_CATALOG.map((b) => {
              const st = branchStats(b.id);
              return (
                <div key={b.id} className="wg-branch-mini">
                  <strong>{b.shortTitle}</strong>
                  <div className="wg-two-col">
                    <label className="wg-lbl">
                      <span className="wg-a">Side A: {Math.round(st.avgA * 100)}% of ready force ({st.uA.toLocaleString()} platforms)</span>
                      <input aria-label={`Side A ${b.shortTitle} Share`} type="range" min={0} max={1} step={0.05} value={st.avgA} onChange={(e) => p.onSetBranchShare("A", b.id, Number(e.target.value))} />
                    </label>
                    <label className="wg-lbl">
                      <span className="wg-b">Side B: {Math.round(st.avgB * 100)}% of ready force ({st.uB.toLocaleString()} platforms)</span>
                      <input aria-label={`Side B ${b.shortTitle} Share`} type="range" min={0} max={1} step={0.05} value={st.avgB} onChange={(e) => p.onSetBranchShare("B", b.id, Number(e.target.value))} />
                    </label>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <section className="wg-box" aria-label="Run settings">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Run settings</span>
          <div className="wg-controls">
            <button type="button" aria-pressed={p.autoRunParams} className={p.autoRunParams ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"} onClick={p.onToggleAutoRunParams}>
              {p.autoRunParams ? "Auto" : "Manual"}
            </button>
            <button type="button" className="wg-btn-xs" aria-expanded={paramsOpen} onClick={() => setParamsOpen((v) => !v)}>
              {paramsOpen ? "Close" : "Advanced"}
            </button>
          </div>
        </div>
        <div className="wg-muted">
          Live window to {windowEnd}, operational MC {p.horizonHours >= 48 ? `D+${Math.round(p.horizonHours / 24)}` : `H+${p.horizonHours}h`}, {p.mcRuns} runs, seed <code className="wg-mono">{p.masterSeed}</code>
        </div>
        <div className="wg-btn-strip" role="group" aria-label="Operational campaign MC horizon">
          {HORIZON_HOUR_PRESETS.map(([hrs, lbl]) => (
            <button key={hrs} type="button" aria-pressed={p.horizonHours === hrs} className={p.horizonHours === hrs ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onHorizonHoursChange(hrs)}>
              {lbl}
            </button>
          ))}
        </div>
        {paramsOpen && (
          <div className="wg-disclosure-body">
            <div className="wg-two-col">
              <label className="wg-lbl">
                <span>Engagement window: <strong>to {windowEnd}</strong> ({p.horizonTicks} steps of {STEP_SECONDS / 60} min)</span>
                <input aria-label="Engagement window length" type="range" min={6} max={30} step={2} value={p.horizonTicks} onChange={(e) => p.onHorizonTicksChange(Number(e.target.value))} />
              </label>
              <label className="wg-lbl">
                <span>Simulation runs: <strong>{p.mcRuns}</strong> (more runs narrow the confidence range)</span>
                <input aria-label="Number of simulation runs" type="range" min={32} max={320} step={16} value={p.mcRuns} onChange={(e) => p.onMcRunsChange(Number(e.target.value))} />
              </label>
            </div>
            <div className="wg-two-col">
              <label className="wg-lbl">
                <span>Purpose of the game</span>
                <select aria-label="Purpose of the game" className="wg-select" value={p.purpose} onChange={(e) => p.onPurposeChange(e.target.value as SessionPurposeKindName)}>
                  {SESSION_PURPOSES.map((sp) => <option key={sp} value={sp}>{sp.replace(/([A-Z])/g, " $1").trim()}</option>)}
                </select>
              </label>
              <label className="wg-lbl">
                <span>Replication number (same number, same result)</span>
                <input aria-label="Replication number" type="number" className="wg-select wg-mono" value={p.masterSeed} onChange={(e) => p.onMasterSeedChange(Number(e.target.value) || 1)} />
              </label>
            </div>
            <label className="wg-chk">
              <input type="checkbox" checked={p.extendedUmbrella} onChange={(e) => p.onExtendedUmbrellaChange(e.target.checked)} />
              <span>Treat allies under an extended nuclear umbrella as nuclear-backed</span>
            </label>
            {p.rationaleBullets.length > 0 && (
              <details className="wg-details">
                <summary>Why auto-select chose this ({p.rationaleBullets.length})</summary>
                <ul className="wg-rationale-list">
                  {p.rationaleBullets.map((b, i) => <li key={i}>{b}</li>)}
                </ul>
              </details>
            )}
          </div>
        )}
      </section>
    </>
  );
}
