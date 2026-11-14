import React, { useMemo } from "react";
import type { CountryProfileDto, ServiceBranchKindName, SessionPurposeKindName } from "@polemos/schemas";
import type {
  CountryDetailRespDto,
  FlashpointDyadDto,
  ResolvedTheaterPostureRespDto,
} from "./coalitionApi.js";
import { CommandBranchesAndParamsBox } from "./CommandBranchesAndParamsBox.js";
import type { DoctrinePreset } from "./forceBranchCatalog.js";
import type { ForceShareMap } from "./StepForcesPanel.js";
import type { TheaterDescriptorDto } from "./wargameClient.js";

export type BranchAutoLocks = Readonly<Record<ServiceBranchKindName, boolean>>;

export interface CommandSetupRailProps {
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly globalTheaters: readonly TheaterDescriptorDto[];
  readonly detailsByIso3: ReadonlyMap<string, CountryDetailRespDto>;
  readonly focusIso3: string;
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly theaterRef: string;
  readonly theaterArchetype: string;
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly sideAShares: ForceShareMap;
  readonly sideBShares: ForceShareMap;
  readonly autoBelligerents: boolean;
  readonly autoTheater: boolean;
  readonly autoBranches: BranchAutoLocks;
  readonly autoRunParams: boolean;
  readonly rationaleBullets: readonly string[];
  readonly horizonTicks: number;
  readonly mcRuns: number;
  readonly masterSeed: number;
  readonly extendedUmbrella: boolean;
  readonly purpose: SessionPurposeKindName;
  readonly onAutoSolveAll: () => void;
  readonly onFocusIso3Change: (iso3: string) => void;
  readonly onYearChange: (yr: number) => void;
  readonly onToggleAutoBelligerents: () => void;
  readonly onApplyPreset: (fp: FlashpointDyadDto) => void;
  readonly onSwapSides: () => void;
  readonly onOpenActorsModal: () => void;
  readonly onToggleAutoTheater: () => void;
  readonly onTheaterRefChange: (ref: string) => void;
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

const fmtTroops = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : `${Math.round(n / 1e3)}k`);
const fmtUsd = (n: number) => (n >= 1e12 ? `$${(n / 1e12).toFixed(2)}T` : `$${(n / 1e9).toFixed(0)}B`);

export function CommandSetupRail(p: CommandSetupRailProps): React.JSX.Element {
  const sortedCountries = useMemo(
    () => [...p.countries].sort((a, b) => a.name.localeCompare(b.name)),
    [p.countries],
  );
  const byIso = useMemo(() => new Map(p.countries.map((c) => [c.iso3, c])), [p.countries]);
  const allBranchesAuto = Object.values(p.autoBranches).every(Boolean);
  const masterAuto = p.autoBelligerents && p.autoTheater && allBranchesAuto && p.autoRunParams;
  const isCore = (p.resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";

  const sumSide = (isos: readonly string[]) => {
    let troops = 0, milex = 0;
    for (const i of isos) {
      const c = byIso.get(i);
      if (!c) continue;
      troops += c.military_capability.active_personnel.value;
      milex += c.military_capability.military_expenditure_usd?.value ?? 0;
    }
    return { troops, milex };
  };
  const stA = sumSide(p.sideA);
  const stB = sumSide(p.sideB);

  return (
    <aside className="wg-cmd-rail" aria-label="Scenario Setup and Coherent Auto-Select Controls">
      <div className={masterAuto ? "wg-auto-banner wg-auto-banner-on" : "wg-auto-banner"}>
        <div className="wg-sec-hdr" style={{ marginBottom: 2 }}>
          <span>COHERENT SCENARIO ENGINE</span>
          <span className={masterAuto ? "wg-pill-ok" : "wg-pill"}>{masterAuto ? "ALL AUTO" : "HYBRID"}</span>
        </div>
        <div className="wg-muted">
          Auto-select resolves peer rivals, treaty allies, Core vs Periphery theater, 4-branch doctrine &amp; sealift caps coherently.
        </div>
        <button type="button" className="wg-btn wg-btn-pri wg-w100" onClick={p.onAutoSolveAll}>
          AUTO-SOLVE ALL SELECTIONS COHERENTLY
        </button>
      </div>

      <section className="wg-box" aria-label="1. Belligerents and Alliances">
        <div className="wg-sec-hdr">
          <span>1. COUNTRIES &amp; COALITIONS</span>
          <button type="button" className={p.autoBelligerents ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"} onClick={p.onToggleAutoBelligerents}>
            {p.autoBelligerents ? "AUTO: PEER + ALLIES" : "MANUAL ROSTER"}
          </button>
        </div>
        <div className="wg-two-col">
          <label className="wg-lbl">
            <span>Focus State (171 Nations)</span>
            <select aria-label="Focus Sovereign State" className="wg-select" value={p.focusIso3} onChange={(e) => p.onFocusIso3Change(e.target.value)}>
              {sortedCountries.map((c) => <option key={c.iso3} value={c.iso3}>{c.name} ({c.iso3})</option>)}
            </select>
          </label>
          <label className="wg-lbl">
            <span>OSINT Vintage</span>
            <select aria-label="OSINT Vintage Year" className="wg-select" value={p.asOfYear} onChange={(e) => p.onYearChange(Number(e.target.value))}>
              {p.availableYears.map((yr) => <option key={yr} value={yr}>{yr === 2021 ? "2021 Backcast" : `${yr} Current`}</option>)}
            </select>
          </label>
        </div>
        <label className="wg-lbl">
          <span>Or Load 24 Global Flashpoints</span>
          <select
            aria-label="Global Flashpoint Preset"
            className="wg-select"
            value=""
            onChange={(e) => {
              const fp = p.flashpoints.find((f) => f.dyad_id === e.target.value);
              if (fp) p.onApplyPreset(fp);
            }}
          >
            <option value="">-- Jump to Global Flashpoint Dyad --</option>
            {p.flashpoints.map((fp) => (
              <option key={fp.dyad_id} value={fp.dyad_id}>
                {fp.side_a_hint.slice(0, 2).join("+")} vs {fp.side_b_hint.slice(0, 2).join("+")} ({fp.theater_ref.replace(/_/g, " ")})
              </option>
            ))}
          </select>
        </label>
        <div className="wg-cmd-sides">
          <div className="wg-side-mini wg-side-card-a">
            <div className="wg-kv"><strong>[SIDE A] {p.sideA.join(" + ") || "None"}</strong><span>{fmtTroops(stA.troops)} | {fmtUsd(stA.milex)}</span></div>
          </div>
          <div className="wg-side-mini wg-side-card-b">
            <div className="wg-kv"><strong>[SIDE B] {p.sideB.join(" + ") || "None"}</strong><span>{fmtTroops(stB.troops)} | {fmtUsd(stB.milex)}</span></div>
          </div>
          {p.neutrals.length > 0 && <div className="wg-muted">Neutrals / Buffers: {p.neutrals.join(", ")}</div>}
        </div>
        <div className="wg-controls" style={{ justifyContent: "space-between" }}>
          <button type="button" className="wg-btn-xs" onClick={p.onSwapSides}>Swap A &lt;-&gt; B</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={p.onOpenActorsModal}>Customize 171-State Roster...</button>
        </div>
      </section>

      <section className="wg-box" aria-label="2. Operational Theater and Posture">
        <div className="wg-sec-hdr">
          <span>2. THEATER &amp; POSTURE</span>
          <button type="button" className={p.autoTheater ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"} onClick={p.onToggleAutoTheater}>
            {p.autoTheater ? "AUTO: CORE COMP" : "MANUAL REGION"}
          </button>
        </div>
        <select aria-label="Operational Theater Selection" className="wg-select" value={p.autoTheater ? "auto_security_competition" : p.theaterRef} onChange={(e) => p.onTheaterRefChange(e.target.value)}>
          <option value="auto_security_competition">AUTO: Primary Security Competition (Core)</option>
          <option value="auto_dyad">Dynamic Any-Dyad Geodesic Frontline</option>
          {p.globalTheaters.map((t) => <option key={t.id} value={t.id}>{t.name} [{t.macro_region ?? "Global"}]</option>)}
        </select>
        <div className={isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"}>
          <div className="wg-kv">
            <strong>{p.resolvedPosture?.resolved_theater.name ?? "Resolving..."}</strong>
            <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "CORE" : "PERIPHERY"}</span>
          </div>
          <div className="wg-muted">Archetype: <code>{p.theaterArchetype}</code></div>
        </div>
      </section>

      <CommandBranchesAndParamsBox
        sideA={p.sideA} sideB={p.sideB} detailsByIso3={p.detailsByIso3}
        sideAShares={p.sideAShares} sideBShares={p.sideBShares} autoBranches={p.autoBranches}
        autoRunParams={p.autoRunParams} rationaleBullets={p.rationaleBullets}
        horizonTicks={p.horizonTicks} mcRuns={p.mcRuns} masterSeed={p.masterSeed}
        extendedUmbrella={p.extendedUmbrella} purpose={p.purpose}
        onToggleBranchAuto={p.onToggleBranchAuto} onSetBranchShare={p.onSetBranchShare}
        onApplyDoctrine={p.onApplyDoctrine} onOpenForcesModal={p.onOpenForcesModal}
        onToggleAutoRunParams={p.onToggleAutoRunParams} onHorizonTicksChange={p.onHorizonTicksChange}
        onMcRunsChange={p.onMcRunsChange} onMasterSeedChange={p.onMasterSeedChange}
        onExtendedUmbrellaChange={p.onExtendedUmbrellaChange} onPurposeChange={p.onPurposeChange}
      />
    </aside>
  );
}
