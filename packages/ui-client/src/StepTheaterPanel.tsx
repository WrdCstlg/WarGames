import React, { useMemo, useState } from "react";
import type { ResolvedTheaterPostureRespDto } from "./coalitionApi.js";
import type { TheaterDescriptorDto } from "./wargameClient.js";

export interface StepTheaterProps {
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly theaterRef: string;
  readonly globalTheaters: readonly TheaterDescriptorDto[];
  readonly resolvedPosture: ResolvedTheaterPostureRespDto | null;
  readonly onTheaterChange: (theaterRef: string) => void;
  readonly onPrevStep: () => void;
  readonly onNextStep: () => void;
}

const REGION_FILTERS = [
  "All Regions",
  "Europe & Arctic",
  "Middle East & North Africa",
  "Eurasia & South Asia",
  "Indo-Pacific",
  "Sub-Saharan Africa",
  "Americas",
] as const;

export function StepTheaterPanel(p: StepTheaterProps): React.JSX.Element {
  const [regionTab, setRegionTab] = useState<string>("All Regions");
  const rp = p.resolvedPosture;
  const primaryId = rp?.primary_security_competition_theater_id ?? "";
  const activeId = rp?.resolved_theater.id ?? p.theaterRef;
  const isCore = (rp?.posture ?? "CoreSecurityCompetition") === "CoreSecurityCompetition";

  const visibleTheaters = useMemo(() => {
    return p.globalTheaters.filter((t) => {
      if (regionTab === "All Regions") return true;
      return (t.macro_region ?? "") === regionTab;
    });
  }, [p.globalTheaters, regionTab]);

  return (
    <section className="wg-studio-page" aria-label="Step 2 Operational Theater and Security Competition vs Periphery">
      <div className="wg-step-banner">
        <div>
          <strong>STEP 2 OF 4 // GLOBAL THEATER: SECURITY COMPETITION VS PERIPHERY</strong>
          <div className="wg-muted">
            By default, any selected dyad fights in its <strong>Primary Security Competition</strong>. Choosing another region in the world shifts distant states into a <strong>Periphery / Expeditionary</strong> conflict.
          </div>
        </div>
        <div className="wg-controls">
          <button type="button" className="wg-btn" onClick={p.onPrevStep}>&lt;- Back: Countries</button>
          <button type="button" className="wg-btn wg-btn-pri" onClick={p.onNextStep}>Next: Select Ground / Air / Navy Forces -&gt;</button>
        </div>
      </div>

      <div className={isCore ? "wg-posture-card wg-posture-core" : "wg-posture-card wg-posture-periph"}>
        <div className="wg-sec-hdr">
          <div>
            <span className={isCore ? "wg-badge-core" : "wg-badge-periph"}>
              {isCore ? "CORE SECURITY COMPETITION" : "PERIPHERY / EXPEDITIONARY THEATER"}
            </span>
            <strong style={{ marginLeft: 10, fontSize: "0.86rem" }}>
              Active Theater: {rp?.resolved_theater.name ?? p.theaterRef}
            </strong>
          </div>
          <div className="wg-controls">
            <button
              type="button"
              className={p.theaterRef === "auto_security_competition" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => p.onTheaterChange("auto_security_competition")}
            >
              Reset to Primary Security Competition ({rp?.primary_security_competition_theater_name ?? "Auto"})
            </button>
            <button
              type="button"
              className={p.theaterRef === "auto_dyad" ? "wg-btn wg-btn-pri" : "wg-btn"}
              onClick={() => p.onTheaterChange("auto_dyad")}
            >
              Generate Exact Geodesic Border Midpoint
            </button>
          </div>
        </div>
        <div style={{ fontSize: "0.73rem", lineHeight: 1.45 }}>
          {rp?.rationale ?? "Resolving geodesic distances and Boulding Loss-of-Strength Gradients..."}
        </div>
      </div>

      <div className="wg-two-col" style={{ gridTemplateColumns: "1.65fr 1fr" }}>
        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span>24 WORLD OPERATIONAL THEATERS (SELECT ANY REGION ON EARTH)</span>
            <span className="wg-pill">{visibleTheaters.length} Regions Shown</span>
          </div>
          <div className="wg-btn-strip" role="tablist" aria-label="Filter theaters by world region">
            {REGION_FILTERS.map((rf) => (
              <button
                key={rf}
                type="button"
                role="tab"
                aria-selected={regionTab === rf}
                className={regionTab === rf ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"}
                onClick={() => setRegionTab(rf)}
              >
                {rf}
              </button>
            ))}
          </div>

          <div className="wg-theater-grid">
            {visibleTheaters.map((th) => {
              const selected = activeId === th.id;
              const isPrimary = primaryId === th.id;
              return (
                <button
                  key={th.id}
                  type="button"
                  className={selected ? "wg-th-card wg-th-card-sel" : "wg-th-card"}
                  onClick={() => p.onTheaterChange(isPrimary ? "auto_security_competition" : th.id)}
                >
                  <div className="wg-ucard-top">
                    <strong>{th.name}</strong>
                    <span className={isPrimary ? "wg-badge-core" : "wg-tag"}>
                      {isPrimary ? "PRIMARY COMPETITION" : "PERIPHERY OPTION"}
                    </span>
                  </div>
                  <div className="wg-muted">{th.macro_region ?? "Global"} | {th.center_lat.toFixed(1)} deg, {th.center_lon.toFixed(1)} deg</div>
                  <div style={{ fontSize: "0.66rem", color: "#bcd4ec", marginTop: 3 }}>{th.subtitle}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div className="wg-box">
          <div className="wg-sec-hdr">
            <span>POWER PROJECTION &amp; BOULDING LSG REACH</span>
            <span className="wg-pill">{isCore ? "alpha = 0.045" : "Periphery alpha = 0.085"}</span>
          </div>
          <div className="wg-muted">
            States &lt;= 2,100 km (or bordering the theater) fight on interior homeland lines; distant states suffer steeper logistical decay and require airlift/sealift in periphery theaters.
          </div>
          <div className="wg-scroll" style={{ maxHeight: 340 }}>
            <table className="wg-tbl">
              <caption>Belligerent WGS-84 distance to theater and Boulding Loss-of-Strength multiplier</caption>
              <thead>
                <tr>
                  <th scope="col">State</th>
                  <th scope="col">Side</th>
                  <th scope="col">Dist (km)</th>
                  <th scope="col">Posture</th>
                  <th scope="col">LSG Reach</th>
                </tr>
              </thead>
              <tbody>
                {(rp?.members ?? []).map((m) => (
                  <tr key={`${m.faction_id}-${m.iso3}`}>
                    <td><strong>{m.iso3}</strong></td>
                    <td>{m.faction_id === 1 ? "[SIDE A]" : "[SIDE B]"}</td>
                    <td>{m.distance_to_theater_km.toLocaleString()} km</td>
                    <td>
                      <span className="wg-tag">
                        {m.is_local_homeland ? "HOMELAND / LOCAL" : "EXPEDITIONARY"}
                      </span>
                    </td>
                    <td><strong>{Math.round(m.boulding_lsg * 100)}%</strong></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </section>
  );
}
