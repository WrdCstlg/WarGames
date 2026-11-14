import React from "react";
import type { ServiceBranchKindName, SessionPurposeKindName } from "@polemos/schemas";
import { SESSION_PURPOSES, type CountryDetailRespDto } from "./coalitionApi.js";
import type { BranchAutoLocks } from "./CommandSetupRail.js";
import { DOCTRINE_PRESETS, SERVICE_BRANCH_CATALOG, type DoctrinePreset } from "./forceBranchCatalog.js";
import type { ForceShareMap } from "./StepForcesPanel.js";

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
  readonly onMcRunsChange: (n: number) => void;
  readonly onMasterSeedChange: (n: number) => void;
  readonly onExtendedUmbrellaChange: (b: boolean) => void;
  readonly onPurposeChange: (p: SessionPurposeKindName) => void;
}

export function CommandBranchesAndParamsBox(p: CommandBranchesAndParamsProps): React.JSX.Element {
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
      <section className="wg-box" aria-label="3. Ground Air Navy and Joint Enablers">
        <div className="wg-sec-hdr">
          <span>3. GROUND / AIR / NAVY / IADS</span>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenForcesModal}>20-Class Matrix...</button>
        </div>
        <select
          aria-label="Apply Manual Doctrine Preset"
          className="wg-select"
          value=""
          onChange={(e) => {
            const dp = DOCTRINE_PRESETS.find((d) => d.id === e.target.value);
            if (dp) p.onApplyDoctrine(dp);
          }}
        >
          <option value="">-- Apply Manual Force Doctrine Preset --</option>
          {DOCTRINE_PRESETS.map((dp) => <option key={dp.id} value={dp.id}>{dp.label} ({dp.description})</option>)}
        </select>
        {SERVICE_BRANCH_CATALOG.map((b) => {
          const st = branchStats(b.id);
          const isAuto = p.autoBranches[b.id];
          return (
            <div key={b.id} className="wg-branch-mini">
              <div className="wg-kv">
                <strong>{b.shortTitle}</strong>
                <button type="button" className={isAuto ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"} onClick={() => p.onToggleBranchAuto(b.id)}>
                  {isAuto ? "AUTO" : "MANUAL"}
                </button>
              </div>
              <div className="wg-two-col">
                <label className="wg-lbl">
                  <span style={{ color: "#7dd3fc" }}>A: {Math.round(st.avgA * 100)}% ({st.uA.toLocaleString()})</span>
                  <input aria-label={`Side A ${b.shortTitle} Share`} type="range" min={0} max={1} step={0.05} value={st.avgA} onChange={(e) => p.onSetBranchShare("A", b.id, Number(e.target.value))} />
                </label>
                <label className="wg-lbl">
                  <span style={{ color: "#fca5a5" }}>B: {Math.round(st.avgB * 100)}% ({st.uB.toLocaleString()})</span>
                  <input aria-label={`Side B ${b.shortTitle} Share`} type="range" min={0} max={1} step={0.05} value={st.avgB} onChange={(e) => p.onSetBranchShare("B", b.id, Number(e.target.value))} />
                </label>
              </div>
            </div>
          );
        })}
      </section>

      <section className="wg-box" aria-label="4. Deterrence Horizon and Sweep Parameters">
        <div className="wg-sec-hdr">
          <span>4. HORIZON, DETERRENCE &amp; SWEEP</span>
          <button type="button" className={p.autoRunParams ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"} onClick={p.onToggleAutoRunParams}>
            {p.autoRunParams ? "AUTO" : "MANUAL"}
          </button>
        </div>
        <div className="wg-two-col">
          <label className="wg-lbl">
            <span>Unfold Horizon: <strong>{p.horizonTicks}t</strong></span>
            <input aria-label="Campaign Unfold Horizon Ticks" type="range" min={6} max={30} step={2} value={p.horizonTicks} onChange={(e) => p.onHorizonTicksChange(Number(e.target.value))} />
          </label>
          <label className="wg-lbl">
            <span>MC Trials: <strong>{p.mcRuns}</strong></span>
            <input aria-label="Monte Carlo Realizations" type="range" min={32} max={320} step={16} value={p.mcRuns} onChange={(e) => p.onMcRunsChange(Number(e.target.value))} />
          </label>
        </div>
        <div className="wg-two-col">
          <label className="wg-lbl">
            <span>Purpose</span>
            <select aria-label="Session Purpose" className="wg-select" value={p.purpose} onChange={(e) => p.onPurposeChange(e.target.value as SessionPurposeKindName)}>
              {SESSION_PURPOSES.map((sp) => <option key={sp} value={sp}>{sp}</option>)}
            </select>
          </label>
          <label className="wg-lbl">
            <span>Seed</span>
            <input aria-label="Master Seed" type="number" className="wg-select" value={p.masterSeed} onChange={(e) => p.onMasterSeedChange(Number(e.target.value) || 1)} />
          </label>
        </div>
        <label className="wg-chk">
          <input type="checkbox" checked={p.extendedUmbrella} onChange={(e) => p.onExtendedUmbrellaChange(e.target.checked)} />
          <span>Extended Nuclear Umbrella (D-019 / RAND RR-3144)</span>
        </label>
        {p.rationaleBullets.length > 0 && (
          <ul className="wg-rationale-list">
            {p.rationaleBullets.map((b, i) => <li key={i}>{b}</li>)}
          </ul>
        )}
      </section>
    </>
  );
}
