import React from "react";
import type { ScaleTierName, PerceptualFilterModeName } from "@polemos/schemas";
import { describeSidc2525e } from "@polemos/symbology-msdl";

export function App(): React.JSX.Element {
  const activeScale: ScaleTierName = "Operational";
  const filterMode: PerceptualFilterModeName = "FactionSensorFiltered";
  const sampleSymbol = describeSidc2525e("10031000161211000000", activeScale);

  return (
    <main style={{ fontFamily: "monospace", padding: "1.5rem", background: "#0b1017", color: "#dce6f2", minHeight: "100vh" }}>
      <header style={{ borderBottom: "1px solid #25364a", paddingBottom: "0.75rem", marginBottom: "1rem" }}>
        <h1 style={{ margin: 0, fontSize: "1.25rem" }}>PROJECT POLEMOS // C4ISR WORKSPACE SHELL</h1>
        <p style={{ margin: "0.25rem 0 0 0", color: "#8aa0b8" }}>
          Scale Tier: {activeScale} | Perceptual Filter: {filterMode}
        </p>
      </header>
      <section>
        <h2 style={{ fontSize: "1rem" }}>Verified MIL-STD-2525E Track Descriptor</h2>
        <pre style={{ background: "#131c27", padding: "0.75rem", borderRadius: "4px" }}>
          {JSON.stringify(sampleSymbol, null, 2)}
        </pre>
      </section>
    </main>
  );
}
