import React, { Suspense, lazy, useMemo, useState } from "react";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import { SESSION_ROLES, type SessionRoleName } from "./wargameClient.js";

const TacticalCopView = lazy(() => import("./TacticalCopView.js"));
const CoalitionLabView = lazy(() => import("./CoalitionLabView.js"));

type WorkspaceMode = "COALITION_LAB" | "TACTICAL_COP";

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const [workspace, setWorkspace] = useState<WorkspaceMode>("COALITION_LAB");
  const [role, setRole] = useState<SessionRoleName>("WhiteCellAdjudicator");

  return (
    <div className="wg-app">
      <header className="wg-topbar">
        <div className="wg-brand">
          <strong>POLEMOS // GLOBAL COALITION &amp; JOINT CONVENTIONAL WARGAME</strong>
          <span className="wg-sub">
            Academic Open-Source Wargaming Platform (D-015..D-025) | 2525E {symOk ? "OK" : "ERR"} | Anonymous Role (Zero PII)
          </span>
        </div>

        <div className="wg-controls">
          <div role="tablist" aria-label="Polemos Primary Workspaces" className="wg-controls">
            <button
              role="tab"
              aria-selected={workspace === "COALITION_LAB"}
              type="button"
              className={workspace === "COALITION_LAB" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => setWorkspace("COALITION_LAB")}
            >
              [1] GLOBAL COALITION &amp; DETERRENCE LAB
            </button>
            <button
              role="tab"
              aria-selected={workspace === "TACTICAL_COP"}
              type="button"
              className={workspace === "TACTICAL_COP" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => setWorkspace("TACTICAL_COP")}
            >
              [2] JOINT TACTICAL MAP COP
            </button>
          </div>

          <label className="wg-inline-lbl">
            <span>Role:</span>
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

          <span className="wg-pill-ok">CONVENTIONAL ONLY // NO WMD</span>
        </div>
      </header>

      <Suspense fallback={<div className="wg-empty">Loading workspace module...</div>}>
        {workspace === "COALITION_LAB" ? <CoalitionLabView role={role} /> : <TacticalCopView role={role} />}
      </Suspense>
    </div>
  );
}
