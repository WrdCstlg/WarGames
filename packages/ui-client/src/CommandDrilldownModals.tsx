import React, { useRef } from "react";
import type {
  AggregateEquipmentClassName,
  CountryProfileDto,
  ServiceBranchKindName,
  SessionPurposeKindName,
} from "@polemos/schemas";
import type {
  CoalitionRunRecordDto,
  CountryDetailRespDto,
  FlashpointDyadDto,
  ResolvedTheaterPostureRespDto,
  ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import { useDialogFocusTrap } from "./CountryCombobox.js";
import { DeterrenceAndSweepPanel } from "./DeterrenceAndSweepPanel.js";
import type { DoctrinePreset } from "./forceBranchCatalog.js";
import { StepActorsPanel } from "./StepActorsPanel.js";
import { StepForcesPanel, type ForceShareMap } from "./StepForcesPanel.js";

export type CommandModalKind = "NONE" | "ACTORS" | "FORCES" | "OUTCOMES";

export interface CommandDrilldownModalsProps {
  readonly activeModal: CommandModalKind;
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly detailsByIso3: ReadonlyMap<string, CountryDetailRespDto>;
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly inspectedIso3: string;
  readonly sideAShares: ForceShareMap;
  readonly sideBShares: ForceShareMap;
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly purpose: SessionPurposeKindName;
  readonly masterSeed: number;
  readonly mcRuns: number;
  readonly extendedUmbrella: boolean;
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
  readonly busy: boolean;
  readonly onClose: () => void;
  readonly onYearChange: (yr: number) => void;
  readonly onApplyPreset: (fp: FlashpointDyadDto) => void;
  readonly onApplyBloc: (members: readonly string[], target: "A" | "B") => void;
  readonly onAssignSide: (iso3: string, target: "A" | "B" | "N" | "NONE") => void;
  readonly onSwapSides: () => void;
  readonly onInspectCountry: (iso3: string) => void;
  readonly onOpenSourcesDrawer: () => void;
  readonly onApplyDoctrine: (preset: DoctrinePreset, target: "BOTH" | "A" | "B") => void;
  readonly onSetBranchShare: (side: "A" | "B", branch: ServiceBranchKindName, share: number) => void;
  readonly onSetClassShare: (side: "A" | "B", cls: AggregateEquipmentClassName, share: number) => void;
  readonly onPurposeChange: (p: SessionPurposeKindName) => void;
  readonly onMasterSeedChange: (s: number) => void;
  readonly onMcRunsChange: (n: number) => void;
  readonly onExtendedUmbrellaChange: (b: boolean) => void;
  readonly onValidate: () => void;
  readonly onLaunchFromModal: () => void;
}

export function CommandDrilldownModals(p: CommandDrilldownModalsProps): React.JSX.Element | null {
  const dlgRef = useRef<HTMLDivElement | null>(null);
  useDialogFocusTrap(p.activeModal !== "NONE", p.onClose, dlgRef);

  if (p.activeModal === "NONE") return null;

  const title =
    p.activeModal === "ACTORS"
      ? "All 171 sovereign countries, flashpoints and alliances"
      : p.activeModal === "FORCES"
        ? "Force commitment by service branch and equipment class"
        : "Outcome detail, sensitivity and course-of-action comparison";

  return (
    <div className="wg-modal-backdrop" onClick={p.onClose} role="presentation">
      <div ref={dlgRef} tabIndex={-1} className="wg-drawer-panel" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.stopPropagation()} style={{ width: "min(1160px, 96vw)" }}>
        <div className="wg-sec-hdr">
          <strong>{title}</strong>
          <button type="button" className="wg-btn" onClick={p.onClose}>Close &amp; return to Command Center</button>
        </div>

        {p.activeModal === "ACTORS" && (
          <StepActorsPanel
            asOfYear={p.asOfYear} availableYears={p.availableYears} countries={p.countries} flashpoints={p.flashpoints}
            sideA={p.sideA} sideB={p.sideB} neutrals={p.neutrals} inspectedIso3={p.inspectedIso3}
            onYearChange={p.onYearChange} onApplyPreset={p.onApplyPreset} onApplyBloc={p.onApplyBloc}
            onAssignSide={p.onAssignSide} onSwapSides={p.onSwapSides} onInspectCountry={p.onInspectCountry}
            onOpenSourcesDrawer={p.onOpenSourcesDrawer} onNextStep={p.onClose}
          />
        )}

        {p.activeModal === "FORCES" && (
          <StepForcesPanel
            sideA={p.sideA} sideB={p.sideB} detailsByIso3={p.detailsByIso3}
            sideAShares={p.sideAShares} sideBShares={p.sideBShares} resolvedPosture={p.resolvedPosture}
            purpose={p.purpose} masterSeed={p.masterSeed} mcRuns={p.mcRuns} extendedUmbrella={p.extendedUmbrella}
            validation={p.validation} busy={p.busy} onApplyDoctrine={p.onApplyDoctrine}
            onSetBranchShare={p.onSetBranchShare} onSetClassShare={p.onSetClassShare}
            onPurposeChange={p.onPurposeChange} onMasterSeedChange={p.onMasterSeedChange}
            onMcRunsChange={p.onMcRunsChange} onExtendedUmbrellaChange={p.onExtendedUmbrellaChange}
            onValidate={p.onValidate} onLaunchCampaign={() => { p.onClose(); p.onLaunchFromModal(); }}
            onPrevStep={p.onClose}
          />
        )}

        {p.activeModal === "OUTCOMES" && <DeterrenceAndSweepPanel validation={p.validation} run={p.run} />}
      </div>
    </div>
  );
}
