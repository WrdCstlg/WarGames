import React from "react";
import { SERVICE_BRANCH_CATALOG } from "./forceBranchCatalog.js";
import { fmtHPlus, plainLabel, shareOf, sideHidden } from "./staffBriefModel.js";
import type { LiveOutcomeDto, LiveSideDto } from "./wargameClient.js";

export interface ForceStatePanelProps {
  readonly live: LiveOutcomeDto;
  readonly nameA: string;
  readonly nameB: string;
  readonly runCount: number;
}

/** Engine values arrive as fractions (0.92) or percentages (92); print whole percent either way. */
const pct = (v: number): string => `${Math.round(v <= 1 ? v * 100 : v)}%`;
const lostOf = (lost: number, of: number): string =>
  `${lost.toLocaleString()} of ${of.toLocaleString()} (${shareOf(lost, of)})`;

function sideRow(label: string, cls: string, s: LiveSideDto): React.JSX.Element {
  if (sideHidden(s)) {
    return (
      <tr>
        <th scope="row" className={cls}>{label}</th>
        <td colSpan={6}>Hidden by fog of war ({s.lost_hulls.toLocaleString()} destroyed in recent engagements)</td>
      </tr>
    );
  }
  const km = Math.abs(s.flot_progress_km);
  return (
    <tr>
      <th scope="row" className={cls}>{label}</th>
      <td>{plainLabel(s.active_doctrine)}</td>
      <td>{plainLabel(s.campaign_phase)}</td>
      <td>{km < 0.5 ? "No change" : `${s.flot_progress_km > 0 ? "Advanced" : "Gave up"} ${km.toFixed(1)} km`}</td>
      <td className="wg-mono">{pct(s.mean_readiness_pct)}</td>
      <td className="wg-mono">{pct(s.munition_remaining_ratio)}</td>
      <td className="wg-mono">{lostOf(s.lost_hulls, s.initial_hulls)}</td>
    </tr>
  );
}

/** What the engine observed in the single map playthrough: posture, forward line, sustainment and real branch losses. */
export function ForceStatePanel({ live, nameA, nameB, runCount }: ForceStatePanelProps): React.JSX.Element {
  const sides = [live.side_a, live.side_b];
  return (
    <section className="wg-box" aria-labelledby="wg-ops-h">
      <div className="wg-sec-hdr">
        <span id="wg-ops-h" className="wg-card-title">Operational picture: this playthrough to {fmtHPlus(live.sim_elapsed_seconds)}</span>
        <span className="wg-pill">Assessment: {plainLabel(live.simulated_outcome_regime)}</span>
      </div>
      <p className="wg-guide-p">
        Observed in one playthrough on the map. The statistical estimate above comes from {runCount} separate runs of the
        campaign model to its conclusion, so the two will differ.
      </p>
      <div className="wg-tbl-wrap">
        <table className="wg-tbl">
          <caption>Posture, forward line movement and sustainment by side</caption>
          <thead>
            <tr>
              <th scope="col">Side</th>
              <th scope="col">Doctrine</th>
              <th scope="col">Phase of operation</th>
              <th scope="col">Forward line</th>
              <th scope="col">Readiness</th>
              <th scope="col">Munitions left</th>
              <th scope="col">Platforms lost</th>
            </tr>
          </thead>
          <tbody>
            {sideRow(`Side A (${nameA})`, "wg-a", live.side_a)}
            {sideRow(`Side B (${nameB})`, "wg-b", live.side_b)}
          </tbody>
        </table>
      </div>
      <table className="wg-tbl">
        <caption>Platforms lost by service branch, as observed (lost of committed)</caption>
        <thead>
          <tr>
            <th scope="col">Service branch</th>
            <th scope="col">Side A ({nameA})</th>
            <th scope="col">Side B ({nameB})</th>
          </tr>
        </thead>
        <tbody>
          {SERVICE_BRANCH_CATALOG.map((br) => (
            <tr key={br.id}>
              <th scope="row">{br.shortTitle}</th>
              {sides.map((s) => {
                const hit = s.branches.find((x) => x.branch === br.id);
                return (
                  <td key={s.faction_id} className="wg-mono">
                    {hit ? lostOf(hit.lost_hulls, hit.initial_hulls) : "Hidden by fog of war"}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
