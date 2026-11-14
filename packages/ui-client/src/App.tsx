import React, { Suspense, lazy, useMemo, useState } from "react";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import { SESSION_ROLES, type SessionRoleName } from "./wargameClient.js";

const CommandCenterView = lazy(() => import("./CommandCenterView.js"));

const ROLE_VISIBILITY_LABELS: Readonly<Record<SessionRoleName, string>> = {
  WhiteCellAdjudicator: "Ground truth: sees both sides",
  BlueCommand: "Fog-of-war: Side A sensors only",
  RedCommand: "Fog-of-war: Side B sensors only",
  GreenNeutral: "Observer: read-only neutral view",
};

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const [role, setRole] = useState<SessionRoleName>("WhiteCellAdjudicator");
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
          <label className="wg-inline-lbl">
            <span>View role:</span>
            <select
              aria-label="Session Role"
              className="wg-select-sm"
              value={role}
              onChange={(e) => setRole(e.target.value as SessionRoleName)}
            >
              {SESSION_ROLES.map((r) => (
                <option key={r} value={r}>
                  {r}
                </option>
              ))}
            </select>
          </label>
          <span className={role === "WhiteCellAdjudicator" ? "wg-role-badge wg-role-truth" : "wg-role-badge"}>
            {ROLE_VISIBILITY_LABELS[role]}
          </span>
          <span className="wg-pill-ok">Conventional only (No WMD)</span>
        </div>
      </header>

      <Suspense fallback={<div className="wg-empty">Loading Polemos Command Center...</div>}>
        <CommandCenterView role={role} onScenarioSummaryChange={setScenarioSummary} />
      </Suspense>
    </div>
  );
}
