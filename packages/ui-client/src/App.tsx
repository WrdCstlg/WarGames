import React, { Suspense, lazy, useMemo, useState } from "react";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import { SESSION_ROLES, type SessionRoleName } from "./wargameClient.js";

const WargameStudioView = lazy(() => import("./WargameStudioView.js"));

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const [role, setRole] = useState<SessionRoleName>("WhiteCellAdjudicator");

  return (
    <div className="wg-app">
      <header className="wg-topbar">
        <div className="wg-brand">
          <strong>POLEMOS // GLOBAL MULTI-DOMAIN CONVENTIONAL WARGAME STUDIO</strong>
          <span className="wg-sub">
            171 Sovereign Militaries | 24 Global Theaters (Core Security Competition vs Periphery) | 16 OSINT &amp; Academic Datasets | 2525E {symOk ? "OK" : "ERR"}
          </span>
        </div>

        <div className="wg-controls">
          <label className="wg-inline-lbl">
            <span>Command Role (Fog-of-War):</span>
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

      <Suspense fallback={<div className="wg-empty">Loading Polemos Global Wargame Studio...</div>}>
        <WargameStudioView role={role} />
      </Suspense>
    </div>
  );
}
