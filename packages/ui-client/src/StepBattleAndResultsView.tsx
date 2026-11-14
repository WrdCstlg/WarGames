import React, { useState } from "react";
import type {
  CoalitionRunRecordDto,
  ReplicationVerifyRespDto,
  ValidateCoalitionRespDto,
} from "./coalitionApi.js";
import { DeterrenceAndSweepPanel } from "./DeterrenceAndSweepPanel.js";
import { TacticalCopView } from "./TacticalCopView.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface StepBattleAndResultsProps {
  readonly role: SessionRoleName;
  readonly validation: ValidateCoalitionRespDto | null;
  readonly run: CoalitionRunRecordDto | null;
  readonly repVerify: ReplicationVerifyRespDto | null;
  readonly onPrevStep: () => void;
  readonly onRerunCampaign: () => void;
  readonly onOpenSourcesDrawer: () => void;
  readonly onOpenInjectsModal: () => void;
  readonly onExportAar: () => void;
  readonly onExportSweepCsv: () => void;
  readonly onExportRepPkg: () => void;
  readonly onVerifyReplay: () => void;
}

type BattleLayoutMode = "SPLIT" | "TACTICAL_MAP" | "OUTCOMES_ONLY";

export function StepBattleAndResultsView(p: StepBattleAndResultsProps): React.JSX.Element {
  const [layout, setLayout] = useState<BattleLayoutMode>("SPLIT");

  return (
    <section className="wg-studio-page" style={{ padding: 0, gap: 0 }} aria-label="Step 4 Live Tactical Map COP and Campaign Outcomes">
      <div className="wg-step-banner" style={{ borderRadius: 0, borderLeft: "none", borderRight: "none" }}>
        <div className="wg-controls">
          <button type="button" className="wg-btn" onClick={p.onPrevStep}>&lt;- Adjust Forces</button>
          <div role="tablist" aria-label="Step 4 Battle and Analysis Views" className="wg-controls">
            <button
              type="button"
              role="tab"
              aria-selected={layout === "SPLIT"}
              className={layout === "SPLIT" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => setLayout("SPLIT")}
            >
              Split: Live Map + Outcomes
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={layout === "TACTICAL_MAP"}
              className={layout === "TACTICAL_MAP" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => setLayout("TACTICAL_MAP")}
            >
              Full Tactical Map COP
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={layout === "OUTCOMES_ONLY"}
              className={layout === "OUTCOMES_ONLY" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => setLayout("OUTCOMES_ONLY")}
            >
              Full Outcomes, Deterrence &amp; RDM
            </button>
          </div>
        </div>

        <div className="wg-controls">
          <button type="button" className="wg-btn-xs" onClick={p.onRerunCampaign}>Re-Run Sweep</button>
          <button type="button" className="wg-btn-xs" onClick={p.onOpenInjectsModal}>Classroom Injects &amp; Tier A</button>
          <button type="button" className="wg-btn-xs" onClick={p.onOpenSourcesDrawer}>Static Balance &amp; Sources</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportAar}>Export AAR (.md)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportSweepCsv}>Export Sweep (.csv)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onExportRepPkg}>Replication (.json)</button>
          <button type="button" className="wg-btn-xs" disabled={!p.run} onClick={p.onVerifyReplay}>
            {p.repVerify ? (p.repVerify.bit_identical ? "Replay: BIT-EXACT" : "Replay: DIFF") : "Verify Replay"}
          </button>
        </div>
      </div>

      {layout === "TACTICAL_MAP" && (
        <div className="wg-battle-fill">
          <TacticalCopView role={p.role} />
        </div>
      )}

      {layout === "OUTCOMES_ONLY" && (
        <div className="wg-battle-fill" style={{ overflowY: "auto" }}>
          <DeterrenceAndSweepPanel validation={p.validation} run={p.run} />
        </div>
      )}

      {layout === "SPLIT" && (
        <div className="wg-split-battle">
          <div className="wg-split-map-pane">
            <TacticalCopView role={p.role} />
          </div>
          <div className="wg-split-outcomes-pane">
            <DeterrenceAndSweepPanel validation={p.validation} run={p.run} />
          </div>
        </div>
      )}
    </section>
  );
}
