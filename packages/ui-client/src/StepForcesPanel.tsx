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
    <section className="wg-studio-page" aria-label="Step 3 Ground Air Navy and Enablers Force Selection">
      <div className="wg-step-banner">
        <div>
          <strong>STEP 3 OF 4 // SELECT GROUND FORCES, AIR FORCE, NAVY &amp; JOINT ENABLERS</strong>
          <div className="wg-muted">
            Configure committed shares across all 4 military service branches ({p.sideA.join("+")} vs {p.sideB.join("+")}). Use 1-click doctrine presets, branch master sliders, or fine-grained unit sliders.
          </div>
        </div>
        <div className="wg-controls">
          <button type="button" className="wg-btn" onClick={p.onPrevStep}>&lt;- Back: Theater</button>
          <button type="button" className="wg-btn" disabled={p.busy} onClick={p.onValidate}>Validate Force Conservation</button>
          <button type="button" className="wg-btn wg-btn-fire" disabled={p.busy || p.sideA.length === 0 || p.sideB.length === 0} onClick={p.onLaunchCampaign}>
            {p.busy ? "RUNNING CAMPAIGN..." : "LAUNCH WARGAME & LIVE MAP ->"}
          </button>
        </div>
      </div>

      {isPeriph && (
        <div className="wg-posture-card wg-posture-periph">
          <strong>PERIPHERY EXPEDITIONARY LIFT RULE ACTIVE ({p.resolvedPosture?.resolved_theater.name}):</strong>{" "}
          Heavy continental Ground Forces (MBTs, IFVs, SP-Artillery, MLRS) from distant states are constrained by committed{" "}
          <strong>Aerial Refueling &amp; Strategic Airlift</strong> (Air Force) and <strong>Amphibious &amp; Sealift Ships</strong> (Naval Forces). Light Infantry, UCAVs, Fighters, and Fleets deploy without heavy-armor bottlenecks.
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
            <label className="wg-lbl">
              <span style={{ color: "#7dd3fc" }}><strong>Side A Master {activeDesc.shortTitle} Commitment: {Math.round(activeSum.avgA * 100)}%</strong></span>
              <input type="range" min={0} max={1} step={0.05} value={activeSum.avgA} onChange={(e) => p.onSetBranchShare("A", activeDesc.id, Number(e.target.value))} />
            </label>
            <label className="wg-lbl">
              <span style={{ color: "#fca5a5" }}><strong>Side B Master {activeDesc.shortTitle} Commitment: {Math.round(activeSum.avgB * 100)}%</strong></span>
              <input type="range" min={0} max={1} step={0.05} value={activeSum.avgB} onChange={(e) => p.onSetBranchShare("B", activeDesc.id, Number(e.target.value))} />
            </label>
          </div>

          <div className="wg-scroll" style={{ maxHeight: 305 }}>
            {activeDesc.classes.map((cl) => {
              const sA = p.sideAShares[cl.id];
              const sB = p.sideBShares[cl.id];
              const rA = readyStats.calc(p.sideA, cl.id, sA);
              const rB = readyStats.calc(p.sideB, cl.id, sB);
              return (
                <div key={cl.id} className="wg-unit-slider-card">
                  <div className="wg-ucard-top">
                    <div>
                      <strong>{cl.label}</strong> <span className="wg-tag">{cl.roleTag}</span>
                      {isPeriph && cl.heavyContinentalGround && <span className="wg-badge-periph" style={{ marginLeft: 6 }}>SEALIFT/AIRLIFT GATED</span>}
                    </div>
                  </div>
                  <div className="wg-two-col" style={{ marginTop: 4 }}>
                    <label className="wg-lbl">
                      <span>Side A: <strong>{rA.committed.toLocaleString()}</strong> / {rA.ready.toLocaleString()} ready ({Math.round(sA * 100)}%) {rA.sample ? `-- ${rA.sample}` : ""}</span>
                      <input aria-label={`Side A ${cl.label}`} type="range" min={0} max={1} step={0.05} value={sA} onChange={(e) => p.onSetClassShare("A", cl.id, Number(e.target.value))} />
                    </label>
                    <label className="wg-lbl">
                      <span>Side B: <strong>{rB.committed.toLocaleString()}</strong> / {rB.ready.toLocaleString()} ready ({Math.round(sB * 100)}%) {rB.sample ? `-- ${rB.sample}` : ""}</span>
                      <input aria-label={`Side B ${cl.label}`} type="range" min={0} max={1} step={0.05} value={sB} onChange={(e) => p.onSetClassShare("B", cl.id, Number(e.target.value))} />
                    </label>
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        <div className="wg-box">
          <div className="wg-sec-hdr"><span>CAMPAIGN &amp; MONTE CARLO PARAMETERS</span></div>
          <label className="wg-lbl">
            <span>Analytical Purpose (RAND Bartels RGSD-437)</span>
            <select className="wg-select" value={p.purpose} onChange={(e) => p.onPurposeChange(e.target.value as SessionPurposeKindName)}>
              {SESSION_PURPOSES.map((sp) => <option key={sp} value={sp}>{sp}</option>)}
            </select>
          </label>
          <label className="wg-lbl">
            <span>Monte Carlo Realizations: <strong>{p.mcRuns}</strong></span>
            <input type="range" min={16} max={400} step={16} value={p.mcRuns} onChange={(e) => p.onMcRunsChange(Number(e.target.value))} />
          </label>
          <label className="wg-lbl">
            <span>Deterministic ChaCha8Rng Master Seed</span>
            <input type="number" className="wg-select" value={p.masterSeed} onChange={(e) => p.onMasterSeedChange(Number(e.target.value) || 1)} />
          </label>
          <label className="wg-chk">
            <input type="checkbox" checked={p.extendedUmbrella} onChange={(e) => p.onExtendedUmbrellaChange(e.target.checked)} />
            <span>Enable Extended Nuclear Deterrence Umbrella (D-019 / RAND RR-3144; scoped to homeland states in periphery wars)</span>
          </label>
          {p.validation && (
            <div className="wg-range-ok">
              Ring 1A Conservation Verified: <strong>{p.validation.total_allocated_units.toLocaleString()}</strong> ready units across {p.validation.allocated_forces.length} allocations.
            </div>
          )}
          <button type="button" className="wg-btn wg-btn-fire wg-w100" disabled={p.busy} onClick={p.onLaunchCampaign}>
            {p.busy ? "ADJUDICATING CAMPAIGN..." : "EXECUTE CAMPAIGN & OPEN TACTICAL MAP"}
          </button>
        </div>
      </div>
    </section>
  );
}
