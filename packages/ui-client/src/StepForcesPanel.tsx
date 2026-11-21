import React, { useMemo, useState } from "react";
import type {
  AggregateEquipmentClassName,
  ServiceBranchKindName,
  SessionPurposeKindName,
} from "@polemos/schemas";
import {
  SESSION_PURPOSES,
  type CountryDetailRespDto,
  type ResolvedTheaterPostureRespDto,
  type ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import { DOCTRINE_PRESETS, SERVICE_BRANCH_CATALOG, type DoctrinePreset } from "./forceBranchCatalog.js";

export type ForceShareMap = Readonly<Record<AggregateEquipmentClassName, number>>;

export interface StepForcesProps {
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly detailsByIso3: ReadonlyMap<string, CountryDetailRespDto>;
  readonly sideAShares: ForceShareMap;
  readonly sideBShares: ForceShareMap;
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly purpose: SessionPurposeKindName;
  readonly masterSeed: number;
  readonly mcRuns: number;
  readonly extendedUmbrella: boolean;
  readonly validation: ValidateCoalitionRespDto | null;
  readonly busy: boolean;
  readonly onApplyDoctrine: (preset: DoctrinePreset, target: "BOTH" | "A" | "B") => void;
  readonly onSetBranchShare: (side: "A" | "B", branch: ServiceBranchKindName, share: number) => void;
  readonly onSetClassShare: (side: "A" | "B", cls: AggregateEquipmentClassName, share: number) => void;
  readonly onPurposeChange: (p: SessionPurposeKindName) => void;
  readonly onMasterSeedChange: (s: number) => void;
  readonly onMcRunsChange: (n: number) => void;
  readonly onExtendedUmbrellaChange: (b: boolean) => void;
  readonly onValidate: () => void;
  readonly onLaunchCampaign: () => void;
  readonly onPrevStep: () => void;
}

export function StepForcesPanel(p: StepForcesProps): React.JSX.Element {
  const [activeBranch, setActiveBranch] = useState<ServiceBranchKindName>("GroundForces");
  const [presetTarget, setPresetTarget] = useState<"BOTH" | "A" | "B">("BOTH");
  const isPeriph = p.resolvedPosture?.posture === "PeripheryExpeditionary";

  const readyStats = useMemo(() => {
    const calc = (isos: readonly string[], cls: AggregateEquipmentClassName, share: number) => {
      let readyTotal = 0;
      const labels: string[] = [];
      for (const iso of isos) {
        const entry = p.detailsByIso3.get(iso)?.inventory.entries.find((e) => e.equipment_class === cls);
        if (!entry) continue;
        const rdy = Math.floor(entry.inventory_count.value * entry.readiness_rate.value);
        readyTotal += rdy;
        if (labels.length < 2 && rdy > 0) labels.push(`${iso}: ${entry.platform_label.split("(")[0]?.trim()}`);
      }
      return { ready: readyTotal, committed: Math.floor(readyTotal * share), sample: labels.join(" | ") };
    };
    return { calc };
  }, [p.detailsByIso3]);

  const branchSummary = (bId: ServiceBranchKindName) => {
    const b = SERVICE_BRANCH_CATALOG.find((x) => x.id === bId)!;
    let cA = 0, cB = 0, sumShareA = 0, sumShareB = 0;
    for (const cl of b.classes) {
      cA += readyStats.calc(p.sideA, cl.id, p.sideAShares[cl.id]).committed;
      cB += readyStats.calc(p.sideB, cl.id, p.sideBShares[cl.id]).committed;
      sumShareA += p.sideAShares[cl.id];
      sumShareB += p.sideBShares[cl.id];
    }
    return { cA, cB, avgA: sumShareA / b.classes.length, avgB: sumShareB / b.classes.length };
  };

  const activeDesc = SERVICE_BRANCH_CATALOG.find((b) => b.id === activeBranch) ?? SERVICE_BRANCH_CATALOG[0]!;
  const activeSum = branchSummary(activeDesc.id);

  return (
    <section className="wg-studio-page" aria-label="Force commitment by branch and equipment class">
      <div className="wg-step-banner">
        <strong>Forces ({p.sideA.join("+")} vs {p.sideB.join("+")})</strong>
        <div className="wg-controls">
          <button type="button" className="wg-btn" disabled={p.busy} onClick={p.onValidate}>Check force accounting</button>
          <button type="button" className="wg-btn wg-btn-fire" disabled={p.busy || p.sideA.length === 0 || p.sideB.length === 0} onClick={p.onLaunchCampaign}>
            {p.busy ? "Deploying..." : "Launch simulation"}
          </button>
        </div>
      </div>

      {isPeriph && (
        <div className="wg-posture-card wg-posture-periph">
          <strong>Periphery lift cap ({p.resolvedPosture?.resolved_theater.name}):</strong> Distant heavy ground armor is capped by airlift and sealift.
        </div>
      )}

      <div className="wg-box">
        <div className="wg-controls" style={{ justifyContent: "space-between" }}>
          <div className="wg-btn-strip">
            <strong style={{ fontSize: "0.7rem", color: "#a7c4e0", marginRight: 6 }}>1-CLICK DOCTRINE PRESETS:</strong>
            {DOCTRINE_PRESETS.map((dp) => (
              <button key={dp.id} type="button" title={dp.description} className="wg-btn-xs" onClick={() => p.onApplyDoctrine(dp, presetTarget)}>
                {dp.label}
              </button>
            ))}
          </div>
          <label className="wg-inline-lbl">
            <span>Apply Preset To:</span>
            <select aria-label="Doctrine Preset Target" className="wg-select-sm" value={presetTarget} onChange={(e) => setPresetTarget(e.target.value as "BOTH" | "A" | "B")}>
              <option value="BOTH">Both Side A &amp; Side B</option>
              <option value="A">Side A Only</option>
              <option value="B">Side B Only</option>
            </select>
          </label>
        </div>
      </div>

      <div className="wg-branch-tabs" role="tablist" aria-label="Military Service Branches">
        {SERVICE_BRANCH_CATALOG.map((b) => {
          const sm = branchSummary(b.id);
          const on = b.id === activeBranch;
          return (
            <button key={b.id} type="button" role="tab" aria-selected={on} className={on ? "wg-branch-card wg-branch-card-on" : "wg-branch-card"} onClick={() => setActiveBranch(b.id)}>
              <div className="wg-ucard-top">
                <strong>{b.shortTitle.toUpperCase()}</strong>
                <span className="wg-tag">{b.classes.length} Unit Types</span>
              </div>
              <div className="wg-metrics">
                <span style={{ color: "#7dd3fc" }}>Side A: <strong>{sm.cA.toLocaleString()}</strong> ({Math.round(sm.avgA * 100)}%)</span>
                <span style={{ color: "#fca5a5" }}>Side B: <strong>{sm.cB.toLocaleString()}</strong> ({Math.round(sm.avgB * 100)}%)</span>
              </div>
            </button>
          );
        })}
      </div>

      <div className="wg-two-col" style={{ gridTemplateColumns: "1.85fr 1fr" }}>
        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span>{activeDesc.title.toUpperCase()} -- {activeDesc.subtitle}</span>
          </div>
          <div className="wg-two-col">
            {([["A", "#7dd3fc", activeSum.avgA], ["B", "#fca5a5", activeSum.avgB]] as const).map(([s, col, v]) => (
              <label key={s} className="wg-lbl">
                <span style={{ color: col }}><strong>Side {s} {activeDesc.shortTitle}: {Math.round(v * 100)}%</strong></span>
                <input type="range" min={0} max={1} step={0.05} value={v} onChange={(e) => p.onSetBranchShare(s, activeDesc.id, Number(e.target.value))} />
              </label>
            ))}
          </div>

          <div className="wg-scroll" style={{ maxHeight: 305 }}>
            {activeDesc.classes.map((cl) => {
              const sA = p.sideAShares[cl.id], sB = p.sideBShares[cl.id];
              const rA = readyStats.calc(p.sideA, cl.id, sA), rB = readyStats.calc(p.sideB, cl.id, sB);
              return (
                <div key={cl.id} className="wg-unit-slider-card">
                  <div className="wg-ucard-top">
                    <div>
                      <strong>{cl.label}</strong> <span className="wg-tag">{cl.roleTag}</span>
                      {isPeriph && cl.heavyContinentalGround && <span className="wg-badge-periph" style={{ marginLeft: 6 }}>LIFT GATED</span>}
                    </div>
                  </div>
                  <div className="wg-two-col" style={{ marginTop: 4 }}>
                    {([["A", sA, rA], ["B", sB, rB]] as const).map(([s, sh, r]) => (
                      <label key={s} className="wg-lbl">
                        <span>{s}: <strong>{r.committed.toLocaleString()}</strong>/{r.ready.toLocaleString()} ({Math.round(sh * 100)}%) {r.sample ? `-- ${r.sample}` : ""}</span>
                        <input aria-label={`Side ${s} ${cl.label}`} type="range" min={0} max={1} step={0.05} value={sh} onChange={(e) => p.onSetClassShare(s, cl.id, Number(e.target.value))} />
                      </label>
                    ))}
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        <div className="wg-box">
          <div className="wg-sec-hdr"><span>Run parameters</span></div>
          <label className="wg-lbl">
            <span>Purpose</span>
            <select className="wg-select" value={p.purpose} onChange={(e) => p.onPurposeChange(e.target.value as SessionPurposeKindName)}>
              {SESSION_PURPOSES.map((sp) => <option key={sp} value={sp}>{sp}</option>)}
            </select>
          </label>
          <label className="wg-lbl">
            <span>Runs: <strong>{p.mcRuns}</strong></span>
            <input type="range" min={16} max={400} step={16} value={p.mcRuns} onChange={(e) => p.onMcRunsChange(Number(e.target.value))} />
          </label>
          <label className="wg-lbl">
            <span>Seed</span>
            <input type="number" className="wg-select" value={p.masterSeed} onChange={(e) => p.onMasterSeedChange(Number(e.target.value) || 1)} />
          </label>
          <label className="wg-chk">
            <input type="checkbox" checked={p.extendedUmbrella} onChange={(e) => p.onExtendedUmbrellaChange(e.target.checked)} />
            <span>Extended nuclear umbrella</span>
          </label>
          {p.validation && <div className="wg-range-ok">{p.validation.total_allocated_units.toLocaleString()} ready units accounted for.</div>}
        </div>
      </div>
    </section>
  );
}
