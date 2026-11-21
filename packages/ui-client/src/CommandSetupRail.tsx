import React, { useState } from "react";
import type { CountryProfileDto, ServiceBranchKindName, SessionPurposeKindName } from "@polemos/schemas";
import type {
  AllianceHintDto,
  CountryDetailRespDto,
  FlashpointDyadDto,
  ResolvedTheaterPostureRespDto,
} from "./coalitionApi.js";
import { CommandBranchesAndParamsBox } from "./CommandBranchesAndParamsBox.js";
import { formatPlainArchetype } from "./commandCenterUtils.js";
import type { DoctrinePreset } from "./forceBranchCatalog.js";
import { PartiesPickerPanel } from "./PartiesPickerPanel.js";
import type { RosterAction, RosterState } from "./rosterReducer.js";
import type { ForceShareMap } from "./StepForcesPanel.js";
import type { TheaterDescriptorDto } from "./wargameClient.js";

export type BranchAutoLocks = Readonly<Record<ServiceBranchKindName, boolean>>;

export interface CommandSetupRailProps {
  readonly roster: RosterState;
  readonly dispatchRoster: React.Dispatch<RosterAction>;
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly allianceHints: readonly AllianceHintDto[];
  readonly globalTheaters: readonly TheaterDescriptorDto[];
  readonly detailsByIso3: ReadonlyMap<string, CountryDetailRespDto>;
  readonly theaterRef: string;
  readonly theaterArchetype: string;
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly sideAShares: ForceShareMap;
  readonly sideBShares: ForceShareMap;
  readonly autoTheater: boolean;
  readonly autoBranches: BranchAutoLocks;
  readonly autoRunParams: boolean;
  readonly rationaleBullets: readonly string[];
  readonly horizonTicks: number;
  readonly horizonHours: number;
  readonly mcRuns: number;
  readonly masterSeed: number;
  readonly extendedUmbrella: boolean;
  readonly purpose: SessionPurposeKindName;
  readonly onAutoSolveAll: () => void;
  readonly onYearChange: (yr: number) => void;
  readonly onOpenActorsModal: () => void;
  readonly onToggleAutoTheater: () => void;
  readonly onTheaterRefChange: (ref: string) => void;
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

export function CommandSetupRail(p: CommandSetupRailProps): React.JSX.Element {
  const [theaterOpen, setTheaterOpen] = useState(false);
  const allBranchesAuto = Object.values(p.autoBranches).every(Boolean);
  const masterAuto = p.roster.mode === "auto" && p.autoTheater && allBranchesAuto && p.autoRunParams;
  const isCore = (p.resolvedPosture?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";
  const rosterIncomplete = p.roster.rosterErrorCode === "ROSTER_INCOMPLETE" || p.roster.sideA.length === 0 || p.roster.sideB.length === 0;

  return (
    <aside className="wg-cmd-rail" aria-label="Scenario setup and auto-select controls">
      <div className={masterAuto ? "wg-auto-banner wg-auto-banner-on" : "wg-auto-banner"}>
        <div className="wg-sec-hdr" style={{ marginBottom: 2 }}>
          <span className="wg-card-title">Scenario solver</span>
          <span className={masterAuto ? "wg-pill-ok" : "wg-pill"}>{masterAuto ? "All automatic" : "Custom + automatic"}</span>
        </div>
        <div className="wg-muted">
          Auto-select proposes parties, theater, forces, and run settings. Anything you pick is protected unless you confirm replacing it.
        </div>
        <button type="button" className="wg-btn wg-btn-pri wg-w100" onClick={p.onAutoSolveAll}>
          Auto-solve all selections
        </button>
      </div>

      <PartiesPickerPanel
        roster={p.roster}
        asOfYear={p.asOfYear}
        availableYears={p.availableYears}
        countries={p.countries}
        flashpoints={p.flashpoints}
        allianceHints={p.allianceHints}
        dispatch={p.dispatchRoster}
        onYearChange={p.onYearChange}
        onOpenActorsModal={p.onOpenActorsModal}
      />

      <section className={rosterIncomplete ? "wg-box wg-dimmed" : "wg-box"} aria-label="Operational theater">
        <div className="wg-sec-hdr">
          <span className="wg-card-title">Theater</span>
          <div className="wg-controls">
            <button
              type="button" aria-pressed={p.autoTheater}
              className={p.autoTheater ? "wg-auto-pill wg-auto-pill-on" : "wg-auto-pill"}
              onClick={p.onToggleAutoTheater}
            >
              {p.autoTheater ? "Auto" : "Manual"}
            </button>
            <button type="button" className="wg-btn-xs" aria-expanded={theaterOpen} onClick={() => setTheaterOpen((v) => !v)}>
              {theaterOpen ? "Done" : "Change"}
            </button>
          </div>
        </div>
        <div className={isCore ? "wg-posture-mini wg-posture-core" : "wg-posture-mini wg-posture-periph"}>
          <div className="wg-kv">
            <strong>{p.resolvedPosture?.resolved_theater.name ?? "Select both sides"}</strong>
            <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>{isCore ? "Core region" : "Periphery"}</span>
          </div>
          <div className="wg-muted">
            {rosterIncomplete
              ? "Last valid theater shown (greyed out until both sides have at least one country)."
              : `${formatPlainArchetype(p.theaterArchetype)}`}
          </div>
        </div>
        {theaterOpen && (
          <select
            aria-label="Operational Theater Selection" className="wg-select"
            value={p.autoTheater ? "auto_security_competition" : p.theaterRef}
            onChange={(e) => p.onTheaterRefChange(e.target.value)}
          >
            <option value="auto_security_competition">Auto: Primary security-competition region (Core)</option>
            <option value="auto_dyad">Dynamic geodesic frontline between lead capitals</option>
            {p.globalTheaters.map((t) => <option key={t.id} value={t.id}>{t.name} ({t.macro_region ?? "Global"})</option>)}
          </select>
        )}
      </section>

      <CommandBranchesAndParamsBox
        sideA={p.roster.sideA} sideB={p.roster.sideB} detailsByIso3={p.detailsByIso3}
        sideAShares={p.sideAShares} sideBShares={p.sideBShares} autoBranches={p.autoBranches}
        autoRunParams={p.autoRunParams} rationaleBullets={p.rationaleBullets}
        horizonTicks={p.horizonTicks} horizonHours={p.horizonHours} mcRuns={p.mcRuns} masterSeed={p.masterSeed}
        extendedUmbrella={p.extendedUmbrella} purpose={p.purpose}
        onToggleBranchAuto={p.onToggleBranchAuto} onSetBranchShare={p.onSetBranchShare}
        onApplyDoctrine={p.onApplyDoctrine} onOpenForcesModal={p.onOpenForcesModal}
        onToggleAutoRunParams={p.onToggleAutoRunParams} onHorizonTicksChange={p.onHorizonTicksChange}
        onHorizonHoursChange={p.onHorizonHoursChange} onMcRunsChange={p.onMcRunsChange} onMasterSeedChange={p.onMasterSeedChange}
        onExtendedUmbrellaChange={p.onExtendedUmbrellaChange} onPurposeChange={p.onPurposeChange}
      />
    </aside>
  );
}
