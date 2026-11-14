import React, { useMemo, useState } from "react";
import type { CountryProfileDto } from "@polemos/schemas";
import type { FlashpointDyadDto } from "./coalitionApi.js";
import { ALLIANCE_BLOC_PRESETS, macroContinentGroup } from "./forceBranchCatalog.js";

export interface StepActorsProps {
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly inspectedIso3: string;
  readonly onYearChange: (year: number) => void;
  readonly onApplyPreset: (dyad: FlashpointDyadDto) => void;
  readonly onApplyBloc: (members: readonly string[], target: "A" | "B") => void;
  readonly onAssignSide: (iso3: string, target: "A" | "B" | "N" | "NONE") => void;
  readonly onSwapSides: () => void;
  readonly onInspectCountry: (iso3: string) => void;
  readonly onOpenSourcesDrawer: () => void;
  readonly onNextStep: () => void;
}

const CONTINENT_TABS = ["All", "Europe", "MENA", "Indo-Pacific", "Eurasia & S. Asia", "Sub-Saharan Africa", "Americas"] as const;

function fmtTroops(n: number): string {
  return n >= 1_000_000 ? `${(n / 1_000_000).toFixed(2)}M` : `${Math.round(n / 1_000)}k`;
}
function fmtUsdB(n?: number): string {
  if (!n) return "--";
  return n >= 1e12 ? `$${(n / 1e12).toFixed(2)}T` : `$${(n / 1e9).toFixed(1)}B`;
}
function detBadge(p: string): string {
  return p === "IndependentDeterrent" ? "[NUC]" : p === "ExtendedUmbrella" ? "[UMB]" : "[CONV]";
}

export function StepActorsPanel(p: StepActorsProps): React.JSX.Element {
  const [query, setQuery] = useState("");
  const [continent, setContinent] = useState<string>("All");
  const byIso = useMemo(() => new Map(p.countries.map((c) => [c.iso3, c])), [p.countries]);

  const sideStats = (list: readonly string[]) => {
    let troops = 0, milex = 0, gdp = 0;
    for (const iso of list) {
      const c = byIso.get(iso);
      if (!c) continue;
      troops += c.military_capability.active_personnel.value;
      milex += c.military_capability.military_expenditure_usd?.value ?? 0;
      gdp += c.national_resources.gdp_usd.value;
    }
    return { troops, milex, gdp };
  };
  const stA = sideStats(p.sideA);
  const stB = sideStats(p.sideB);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return p.countries.filter((c) => {
      if (continent !== "All" && macroContinentGroup(c.region) !== continent) return false;
      if (!q) return true;
      return c.iso3.toLowerCase().includes(q) || c.name.toLowerCase().includes(q) || c.region.toLowerCase().includes(q);
    });
  }, [p.countries, continent, query]);

  const sideOf = (iso: string): "A" | "B" | "N" | "NONE" =>
    p.sideA.includes(iso) ? "A" : p.sideB.includes(iso) ? "B" : p.neutrals.includes(iso) ? "N" : "NONE";

  return (
    <section className="wg-studio-page" aria-label="Step 1 Belligerents and Coalitions">
      <div className="wg-step-banner">
        <div>
          <strong>STEP 1 OF 4 // SELECT COUNTRIES, COALITIONS OR GLOBAL RIVALRY</strong>
          <div className="wg-muted">
            Choose any dyad or multi-state coalition from {p.countries.length} sovereign governments ({p.asOfYear} OSINT snapshot). Selecting any dyad automatically defaults Step 2 to their primary security-competition region.
          </div>
        </div>
        <div className="wg-controls">
          <label className="wg-inline-lbl">
            <span>OSINT Vintage:</span>
            <select aria-label="OSINT Vintage Year" className="wg-select-sm" value={p.asOfYear} onChange={(e) => p.onYearChange(Number(e.target.value))}>
              {p.availableYears.map((yr) => (
                <option key={yr} value={yr}>{yr === 2021 ? "2021 Historical Backcast" : `${yr} Current OSINT`}</option>
              ))}
            </select>
          </label>
          <button type="button" className="wg-btn" onClick={p.onOpenSourcesDrawer}>View 16 OSINT &amp; Academic Sources</button>
          <button type="button" className="wg-btn wg-btn-pri" disabled={p.sideA.length === 0 || p.sideB.length === 0} onClick={p.onNextStep}>
            Next: Theater &amp; Periphery -&gt;
          </button>
        </div>
      </div>

      <div className="wg-box">
        <div className="wg-sec-hdr">
          <span>QUICK START: 24 GLOBAL SECURITY-COMPETITION FLASHPOINTS &amp; ALLIANCE BLOCS</span>
          <button type="button" className="wg-btn-xs" onClick={p.onSwapSides}>Swap Side A &lt;-&gt; Side B</button>
        </div>
        <div className="wg-preset-scroll">
          {p.flashpoints.map((fp) => (
            <button key={fp.dyad_id} type="button" className="wg-flash-chip" onClick={() => p.onApplyPreset(fp)}>
              <strong>{fp.side_a_hint.slice(0, 2).join("+")} vs {fp.side_b_hint.slice(0, 2).join("+")}</strong>
              <span>{fp.theater_ref.replace(/_/g, " ")}</span>
            </button>
          ))}
        </div>
        <div className="wg-btn-strip">
          <span className="wg-muted">Add Treaty Bloc:</span>
          {ALLIANCE_BLOC_PRESETS.map((b) => (
            <span key={b.id} className="wg-bloc-pair">
              <button type="button" className="wg-btn-xs" onClick={() => p.onApplyBloc(b.members, "A")}>{b.label} -&gt; A</button>
              <button type="button" className="wg-btn-xs" onClick={() => p.onApplyBloc(b.members, "B")}>-&gt; B</button>
            </span>
          ))}
        </div>
      </div>

      <div className="wg-two-col">
        <div className="wg-side-card wg-side-card-a">
          <div className="wg-sec-hdr">
            <span>SIDE A (BLUE COALITION) -- {p.sideA.length} STATES</span>
            <span className="wg-pill">{fmtTroops(stA.troops)} Active | {fmtUsdB(stA.milex)} Defense | {fmtUsdB(stA.gdp)} GDP</span>
          </div>
          <div className="wg-roster-chips">
            {p.sideA.length === 0 && <span className="wg-muted">Select at least 1 state below for Side A.</span>}
            {p.sideA.map((iso, idx) => {
              const c = byIso.get(iso);
              return (
                <div key={iso} className="wg-country-pill wg-pill-blue">
                  <strong>{idx === 0 ? "* " : ""}{iso}</strong>
                  <span>{c?.name ?? iso} {c ? detBadge(c.deterrence_posture.posture) : ""}</span>
                  <button type="button" className="wg-src-btn" onClick={() => { p.onInspectCountry(iso); p.onOpenSourcesDrawer(); }}>OSINT</button>
                  <button type="button" className="wg-btn-xs" aria-label={`Remove ${iso} from Side A`} onClick={() => p.onAssignSide(iso, "NONE")}>x</button>
                </div>
              );
            })}
          </div>
        </div>

        <div className="wg-side-card wg-side-card-b">
          <div className="wg-sec-hdr">
            <span>SIDE B (RED COALITION) -- {p.sideB.length} STATES</span>
            <span className="wg-pill">{fmtTroops(stB.troops)} Active | {fmtUsdB(stB.milex)} Defense | {fmtUsdB(stB.gdp)} GDP</span>
          </div>
          <div className="wg-roster-chips">
            {p.sideB.length === 0 && <span className="wg-muted">Select at least 1 state below for Side B.</span>}
            {p.sideB.map((iso, idx) => {
              const c = byIso.get(iso);
              return (
                <div key={iso} className="wg-country-pill wg-pill-red">
                  <strong>{idx === 0 ? "* " : ""}{iso}</strong>
                  <span>{c?.name ?? iso} {c ? detBadge(c.deterrence_posture.posture) : ""}</span>
                  <button type="button" className="wg-src-btn" onClick={() => { p.onInspectCountry(iso); p.onOpenSourcesDrawer(); }}>OSINT</button>
                  <button type="button" className="wg-btn-xs" aria-label={`Remove ${iso} from Side B`} onClick={() => p.onAssignSide(iso, "NONE")}>x</button>
                </div>
              );
            })}
          </div>
          {p.neutrals.length > 0 && (
            <div className="wg-muted">
              Neutral / Regional Buffer States: {p.neutrals.map((n) => (
                <button key={n} type="button" className="wg-btn-xs" style={{ marginLeft: 4 }} onClick={() => p.onAssignSide(n, "NONE")}>{n} x</button>
              ))}
            </div>
          )}
        </div>
      </div>

      <div className="wg-box wg-grow">
        <div className="wg-controls" style={{ justifyContent: "space-between" }}>
          <div className="wg-btn-strip" role="tablist" aria-label="Filter countries by region">
            {CONTINENT_TABS.map((tab) => (
              <button key={tab} type="button" role="tab" aria-selected={continent === tab} className={continent === tab ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => setContinent(tab)}>
                {tab}
              </button>
            ))}
          </div>
          <input
            aria-label="Search sovereign states"
            className="wg-select-sm"
            style={{ minWidth: 260 }}
            placeholder="Search 171 countries (name, ISO3, region)..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>

        <div className="wg-scroll" style={{ maxHeight: 310 }}>
          <table className="wg-tbl">
            <caption>Showing {filtered.length} of {p.countries.length} recognized sovereign militaries (* denotes coalition lead state)</caption>
            <thead>
              <tr>
                <th scope="col">State</th>
                <th scope="col">Region</th>
                <th scope="col">Active Force</th>
                <th scope="col">Defense Budget</th>
                <th scope="col">Deterrence</th>
                <th scope="col">Current Role</th>
                <th scope="col">Assign to Coalition</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((c) => {
                const cur = sideOf(c.iso3);
                return (
                  <tr key={c.iso3} className={p.inspectedIso3 === c.iso3 ? "wg-ucard-sel" : undefined}>
                    <td><strong>{c.name}</strong> <span className="wg-muted">({c.iso3})</span></td>
                    <td>{c.region}</td>
                    <td>{fmtTroops(c.military_capability.active_personnel.value)}</td>
                    <td>{fmtUsdB(c.military_capability.military_expenditure_usd?.value)}</td>
                    <td><span className="wg-tag">{detBadge(c.deterrence_posture.posture)}</span></td>
                    <td>
                      {cur === "A" ? <strong style={{ color: "#7dd3fc" }}>[SIDE A]</strong>
                        : cur === "B" ? <strong style={{ color: "#fca5a5" }}>[SIDE B]</strong>
                        : cur === "N" ? <span className="wg-tag">[NEUTRAL]</span> : <span className="wg-muted">Unassigned</span>}
                    </td>
                    <td>
                      <div className="wg-controls">
                        <button type="button" className={cur === "A" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onAssignSide(c.iso3, cur === "A" ? "NONE" : "A")}>+ Side A</button>
                        <button type="button" className={cur === "B" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onAssignSide(c.iso3, cur === "B" ? "NONE" : "B")}>+ Side B</button>
                        <button type="button" className={cur === "N" ? "wg-btn-xs wg-chip-on" : "wg-btn-xs"} onClick={() => p.onAssignSide(c.iso3, cur === "N" ? "NONE" : "N")}>Neutral</button>
                        <button type="button" className="wg-src-btn" onClick={() => { p.onInspectCountry(c.iso3); p.onOpenSourcesDrawer(); }}>Inspect</button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}
