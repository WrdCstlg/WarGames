import React, { Suspense, lazy, useMemo, useState } from "react";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import { SESSION_ROLES, type SessionRoleName } from "./wargameClient.js";

const CommandCenterView = lazy(() => import("./CommandCenterView.js"));

/** Wargaming cell names a staff officer already knows, in place of the software identifiers. */
const ROLE_LABELS: Readonly<Record<SessionRoleName, readonly [string, string]>> = {
  WhiteCellAdjudicator: ["White Cell (control)", "Ground truth: sees both sides"],
  BlueCommand: ["Blue Cell (commands Side A)", "Fog of war: Side A sensors only"],
  RedCommand: ["Red Cell (commands Side B)", "Fog of war: Side B sensors only"],
  GreenNeutral: ["Green Cell (observer)", "Observer: read-only neutral view"],
};

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const [role, setRole] = useState<SessionRoleName>("WhiteCellAdjudicator");
  const [guideOpen, setGuideOpen] = useState(false);
  const [scenarioSummary, setScenarioSummary] = useState(
    "United States + 2 vs Russia + 1 -- Baltic Sea & Suwalki Gap (auto) -- 2025 data",
  );

  return (
    <div className="wg-app">
      <header className="wg-topbar">
        <div className="wg-brand">
          <strong>Polemos Command Center</strong>
          <span className="wg-sub" aria-live="polite">
            {scenarioSummary} {symOk ? "" : "(Symbology check warning)"}
          </span>
        </div>

        <div className="wg-controls">
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={() => setGuideOpen(true)}>
            Reader's guide
          </button>
          <label className="wg-inline-lbl">
            <span>Your cell:</span>
            <select
              aria-label="Wargame cell"
              className="wg-select-sm"
              value={role}
              onChange={(e) => setRole(e.target.value as SessionRoleName)}
            >
              {SESSION_ROLES.map((r) => (
                <option key={r} value={r}>
                  {ROLE_LABELS[r][0]}
                </option>
              ))}
            </select>
          </label>
          <span className={role === "WhiteCellAdjudicator" ? "wg-role-badge wg-role-truth" : "wg-role-badge"}>
            {ROLE_LABELS[role][1]}
          </span>
          <span className="wg-pill-ok">Conventional only (No WMD)</span>
        </div>
      </header>

      <Suspense fallback={<div className="wg-empty">Loading Polemos Command Center...</div>}>
        <CommandCenterView
          role={role} guideOpen={guideOpen} onGuideOpenChange={setGuideOpen}
          onScenarioSummaryChange={setScenarioSummary}
        />
      </Suspense>
    </div>
  );
}
