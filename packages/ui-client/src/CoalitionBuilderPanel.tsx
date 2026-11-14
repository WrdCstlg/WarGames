import React, { useMemo, useState } from "react";
import type { CountryProfileDto, DeterrencePostureKindName, SessionPurposeKindName } from "@polemos/schemas";
import { SESSION_PURPOSES, type AllianceHintDto, type FlashpointDyadDto } from "./coalitionApi.js";
import type { SessionRoleName } from "./wargameClient.js";

export interface CoalitionBuilderPanelProps {
  readonly role: SessionRoleName;
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly allianceHints: readonly AllianceHintDto[];
  readonly theaters: readonly { readonly id: string; readonly name: string }[];
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly inspectedIso3: string;
  readonly theaterRef: string;
  readonly purpose: SessionPurposeKindName;
  readonly commitShare: number;
  readonly masterSeed: number;
  readonly mcRuns: number;
  readonly extendedUmbrella: boolean;
  readonly tierACount: number;
  readonly busy: boolean;
  readonly onYearChange: (year: number) => void;
  readonly onApplyPreset: (dyad: FlashpointDyadDto) => void;
  readonly onApplyBloc: (members: readonly string[], target: "A" | "B") => void;
  readonly onAssignSide: (iso3: string, target: "A" | "B" | "N" | "NONE") => void;
  readonly onInspectCountry: (iso3: string) => void;
  readonly onTheaterChange: (id: string) => void;
  readonly onPurposeChange: (p: SessionPurposeKindName) => void;
  readonly onCommitShareChange: (v: number) => void;
  readonly onMasterSeedChange: (v: number) => void;
  readonly onMcRunsChange: (v: number) => void;
  readonly onExtendedUmbrellaChange: (v: boolean) => void;
  readonly onOpenGuidedModal: () => void;
  readonly onValidate: () => void;
  readonly onLaunchCampaign: () => void;
}

const TREATY_BLOCS: ReadonlyArray<{ readonly label: string; readonly iso3: readonly string[] }> = [
  { label: "NATO-Front", iso3: ["USA", "POL", "LTU", "LVA", "EST", "DEU", "GBR", "FIN", "SWE"] },
  { label: "US-JPN-KOR", iso3: ["USA", "JPN", "KOR"] },
  { label: "AUKUS", iso3: ["USA", "GBR", "AUS"] },
];

function postureBadge(kind: DeterrencePostureKindName): string {
  if (kind === "IndependentDeterrent") return "[NUC-IND]";
  if (kind === "ExtendedUmbrella") return "[NUC-UMB]";
  return "[CONV]";
}

export function CoalitionBuilderPanel(p: CoalitionBuilderPanelProps): React.JSX.Element {
  const [filter, setFilter] = useState("");
  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return p.countries;
    return p.countries.filter((c) => c.iso3.toLowerCase().includes(q) || c.name.toLowerCase().includes(q) || c.region.toLowerCase().includes(q));
  }, [p.countries, filter]);

  const sideBadge = (iso3: string): string => {
    if (p.sideA.includes(iso3)) return "[SIDE-A]";
    if (p.sideB.includes(iso3)) return "[SIDE-B]";
    if (p.neutrals.includes(iso3)) return "[NEUTRAL]";
    return "[UNASSIGNED]";
  };

  const atopAllies = useMemo(() => {
    const lead = p.sideA[0];
    if (!lead || p.allianceHints.length === 0) return [];
    return [...new Set(p.allianceHints.filter((a) => a.defense_pact && (a.iso3_a === lead || a.iso3_b === lead)).map((a) => (a.iso3_a === lead ? a.iso3_b : a.iso3_a)))];
  }, [p.sideA, p.allianceHints]);

  return (
    <aside className="wg-side wg-side-left" aria-label="Coalition Builder and Force Commitment">
      <div className="wg-sec-hdr">
        <span>COALITION BUILDER (UC-2)</span>
        <span className="wg-pill">{p.countries.length} STATES</span>
      </div>

      <div className="wg-box">
        <label className="wg-lbl">
          <span>OSINT Snapshot Vintage / Backcast (UC-5)</span>
          <select className="wg-select" value={p.asOfYear} onChange={(e) => p.onYearChange(Number(e.target.value))}>
            {(p.availableYears.length > 0 ? p.availableYears : [2025, 2021]).map((yr) => (
              <option key={yr} value={yr}>
                {yr === 2021 ? "2021 Historical Backcast (RAND RR-A2031-1)" : `${yr} Current Open-Source Baseline`}
              </option>
            ))}
          </select>
        </label>

        {p.flashpoints.length > 0 ? (
          <label className="wg-lbl">
            <span>UCDP Conflict Dyad Quick-Preset</span>
            <select
              className="wg-select"
              defaultValue=""
              onChange={(e) => {
                const dyad = p.flashpoints.find((d) => d.dyad_id === e.target.value);
                if (dyad) p.onApplyPreset(dyad);
              }}
            >
              <option value="" disabled>Select cited UCDP flashpoint preset...</option>
              {p.flashpoints.map((d) => (
                <option key={d.dyad_id} value={d.dyad_id}>
                  {d.dyad_id} ({d.side_a_hint.join("+")} vs {d.side_b_hint.join("+")})
                </option>
              ))}
            </select>
          </label>
        ) : null}

        <div className="wg-btn-strip" aria-label="Treaty and Alliance Bloc Hints">
          {TREATY_BLOCS.map((b) => (
            <button key={b.label} type="button" className="wg-btn-xs" onClick={() => p.onApplyBloc(b.iso3, "A")}>
              +{b.label} (A)
            </button>
          ))}
          {atopAllies.length > 0 ? (
            <button type="button" className="wg-btn-xs wg-btn-pri" onClick={() => p.onApplyBloc([p.sideA[0]!, ...atopAllies], "A")}>
              +ATOP Pacts ({atopAllies.length})
            </button>
          ) : null}
        </div>

        <div className="wg-metrics">
          <span><strong>[SIDE-A]:</strong> {p.sideA.join(", ") || "None"}</span>
          <span><strong>[SIDE-B]:</strong> {p.sideB.join(", ") || "None"}</span>
          <span><strong>[NEUTRAL]:</strong> {p.neutrals.join(", ") || "None"}</span>
        </div>
      </div>

      <label className="wg-lbl">
        <span>Filter Recognized States (ISO-3 / Name / Region)</span>
        <input type="search" className="wg-select" placeholder="Search USA, CHN, IND, PAK, BRA, TUR..." value={filter} onChange={(e) => setFilter(e.target.value)} />
      </label>

      <div className="wg-scroll" role="list" aria-label="State Roster">
        {filtered.map((c) => {
          const badge = sideBadge(c.iso3);
          return (
            <div key={c.iso3} role="listitem" className={p.inspectedIso3 === c.iso3 ? "wg-ucard wg-ucard-sel" : "wg-ucard"}>
              <div className="wg-ucard-top">
                <span><strong>{c.iso3}</strong> {c.name}</span>
                <span className="wg-tag">{badge} {postureBadge(c.deterrence_posture.posture)}</span>
              </div>
              <div className="wg-metrics">
                <span>{c.region}</span>
                <span>Act: {Math.round(c.military_capability.active_personnel.value).toLocaleString()}</span>
              </div>
              <div className="wg-btn-strip">
                <button type="button" className="wg-btn-xs" aria-label={`Assign ${c.name} to Side A`} onClick={() => p.onAssignSide(c.iso3, "A")}>+SIDE-A</button>
                <button type="button" className="wg-btn-xs" aria-label={`Assign ${c.name} to Side B`} onClick={() => p.onAssignSide(c.iso3, "B")}>+SIDE-B</button>
                <button type="button" className="wg-btn-xs" aria-label={`Assign ${c.name} to Neutral`} onClick={() => p.onAssignSide(c.iso3, "N")}>+NEUT</button>
                <button type="button" className="wg-btn-xs" aria-label={`Clear ${c.name} coalition assignment`} onClick={() => p.onAssignSide(c.iso3, "NONE")}>CLR</button>
                <button type="button" className="wg-btn-xs wg-btn-pri" aria-label={`Inspect ${c.name} OSINT sources`} onClick={() => p.onInspectCountry(c.iso3)}>OSINT</button>
              </div>
            </div>
          );
        })}
      </div>

      <div className="wg-box">
        <div className="wg-mode-row">
          <label className="wg-lbl">
            <span>Operational Theater (Preset or Any-Dyad)</span>
            <select className="wg-select" value={p.theaterRef} onChange={(e) => p.onTheaterChange(e.target.value)}>
              <option value="auto_dyad">Auto-Generate WGS-84 Dyad Corridor (Any States)</option>
              {(p.theaters.length > 0 ? p.theaters : [{ id: "suwalki_baltic", name: "Baltic / Suwalki" }]).map((t) => (
                <option key={t.id} value={t.id}>{t.name}</option>
              ))}
            </select>
          </label>
          <label className="wg-lbl">
            <span>Bartels Archetype (RGSD-437)</span>
            <select className="wg-select" value={p.purpose} onChange={(e) => p.onPurposeChange(e.target.value as SessionPurposeKindName)}>
              {SESSION_PURPOSES.map((sp) => <option key={sp} value={sp}>{sp}</option>)}
            </select>
          </label>
        </div>

        <label className="wg-lbl">
          <span>Committed Force Share Across All 16 Classes: {(p.commitShare * 100).toFixed(0)}%</span>
          <input type="range" min={0.05} max={1.0} step={0.05} value={p.commitShare} onChange={(e) => p.onCommitShareChange(Number(e.target.value))} />
        </label>

        <div className="wg-mode-row">
          <label className="wg-lbl">
            <span>ChaCha8 Master Seed</span>
            <input type="number" className="wg-select" value={p.masterSeed} onChange={(e) => p.onMasterSeedChange(Number(e.target.value) || 1)} />
          </label>
          <label className="wg-lbl">
            <span>Monte Carlo Trials</span>
            <input type="number" min={16} max={500} className="wg-select" value={p.mcRuns} onChange={(e) => p.onMcRunsChange(Number(e.target.value) || 64)} />
          </label>
        </div>

        <label className="wg-chk">
          <input type="checkbox" checked={p.extendedUmbrella} onChange={(e) => p.onExtendedUmbrellaChange(e.target.checked)} />
          <span>Enable Extended Nuclear Deterrence Umbrella (D-019)</span>
        </label>

        <button type="button" className="wg-btn" onClick={p.onOpenGuidedModal}>
          GUIDED TIER A / CSV / LOCAL SOURCES ({p.tierACount})
        </button>

        <div className="wg-mode-row">
          <button type="button" className="wg-btn" disabled={p.busy || p.sideA.length === 0 || p.sideB.length === 0} onClick={p.onValidate}>
            VALIDATE OOB
          </button>
          <button
            type="button"
            className="wg-btn wg-btn-pri"
            disabled={p.busy || p.role === "GreenNeutral" || p.sideA.length === 0 || p.sideB.length === 0}
            onClick={p.onLaunchCampaign}
          >
            {p.busy ? "RUNNING..." : "RUN CAMPAIGN + MC"}
          </button>
        </div>
      </div>
    </aside>
  );
}
