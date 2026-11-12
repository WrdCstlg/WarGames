import React, { useEffect, useState } from "react";
import type { ScaleTierName } from "@polemos/schemas";
import {
  describeSidc2525e,
  isValidSidc2525e,
  renderSidc2525eSvg,
} from "@polemos/symbology-msdl";
import type { SessionRoleName } from "./GatewayClient.js";
import {
  getVisibleRosterForRole,
  type TacticalTrackEntry,
} from "./tacticalRoster.js";

export { getVisibleRosterForRole, type TacticalTrackEntry };

const DEFAULT_SIDC = "10031000161211000000";

function toSvgDataUri(sidc: string, scaleTier: ScaleTierName): string {
  return `data:image/svg+xml;utf8,${encodeURIComponent(renderSidc2525eSvg(sidc, scaleTier))}`;
}

export interface TrackTableProps {
  readonly role: SessionRoleName;
  readonly scaleTier: ScaleTierName;
  readonly selectedTrackId: number;
  readonly onSelectTrack: (entry: TacticalTrackEntry) => void;
  readonly resetSignal: number;
}

export function TrackTable(props: TrackTableProps): React.JSX.Element {
  const { role, scaleTier, selectedTrackId, onSelectTrack, resetSignal } = props;
  const visibleTracks = getVisibleRosterForRole(role);
  const [sidcDraft, setSidcDraft] = useState<string>(DEFAULT_SIDC);
  const [lastValidSidc, setLastValidSidc] = useState<string>(DEFAULT_SIDC);

  useEffect(() => {
    setSidcDraft(DEFAULT_SIDC);
    setLastValidSidc(DEFAULT_SIDC);
  }, [resetSignal]);

  const draftIsValid = isValidSidc2525e(sidcDraft);
  const activeSidc = draftIsValid ? sidcDraft : lastValidSidc;
  const inspected = describeSidc2525e(activeSidc, scaleTier);

  const handleSidcChange = (value: string): void => {
    const normalized = value.toUpperCase();
    setSidcDraft(normalized);
    if (isValidSidc2525e(normalized)) {
      setLastValidSidc(normalized);
    }
  };

  return (
    <section className="c4-card" aria-labelledby="track-roster-heading">
      <div className="c4-split">
        <h2 id="track-roster-heading" className="c4-h2">
          MIL-STD-2525E Track Roster ({visibleTracks.length} visible)
        </h2>
        <span className="c4-badge c4-badge-ok">
          {role === "WhiteCellAdjudicator" ? "Adjudicator View" : "SL-13 Sensor-Filtered"}
        </span>
      </div>

      <div className="c4-table-wrap">
        <table className="c4-table">
          <thead>
            <tr>
              <th scope="col">2525E</th>
              <th scope="col">ID / Callsign</th>
              <th scope="col">Domain / Echelon</th>
              <th scope="col">WGS-84 Est.</th>
              <th scope="col">Conf / CEP</th>
              <th scope="col">Target</th>
            </tr>
          </thead>
          <tbody>
            {visibleTracks.map((trk) => {
              const desc = describeSidc2525e(trk.sidc2525e, scaleTier);
              const isSelected = trk.id === selectedTrackId;
              return (
                <tr key={trk.id} className={isSelected ? "c4-row-selected" : undefined}>
                  <td>
                    <img
                      src={toSvgDataUri(trk.sidc2525e, scaleTier)}
                      alt={`${desc.affiliation} ${desc.domain} ${desc.echelon}`}
                      width={42}
                      height={42}
                    />
                  </td>
                  <td>
                    <strong>#{trk.id}</strong> {trk.callsign}
                    <div className="c4-sub">
                      {trk.sourceChannel} | {trk.nativeScale}
                    </div>
                  </td>
                  <td>
                    {desc.domain} / {desc.echelon}
                    <div className="c4-sub">
                      {desc.affiliation} ({desc.frameShape})
                    </div>
                  </td>
                  <td>
                    {trk.posWgs84.lat_deg.toFixed(3)}N, {trk.posWgs84.lon_deg.toFixed(3)}E
                    <div className="c4-sub">Alt {trk.posWgs84.alt_m} m</div>
                  </td>
                  <td>
                    {trk.confidencePct}%
                    <div className="c4-sub">CEP {trk.cepMeters} m</div>
                  </td>
                  <td>
                    <button
                      type="button"
                      className={isSelected ? "c4-btn c4-btn-primary" : "c4-btn"}
                      onClick={() => {
                        onSelectTrack(trk);
                        handleSidcChange(trk.sidc2525e);
                      }}
                    >
                      {isSelected ? "Active" : "Select"}
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      <div className="c4-banner">
        <div className="c4-row-center">
          <img src={toSvgDataUri(activeSidc, scaleTier)} alt={`SIDC ${activeSidc}`} width={46} height={46} />
          <div className="c4-field">
            <label className="c4-label" htmlFor="sidc-inspector-input">
              MIL-STD-2525E SIDC Inspector (20-30 chars)
            </label>
            <input
              id="sidc-inspector-input"
              className="c4-input"
              type="text"
              value={sidcDraft}
              onChange={(e) => handleSidcChange(e.target.value)}
              aria-invalid={!draftIsValid}
            />
          </div>
          <button type="button" className="c4-btn" onClick={() => handleSidcChange(DEFAULT_SIDC)}>
            Reset SIDC
          </button>
        </div>
        <div className="c4-kv" role="status" aria-live="polite">
          <span>
            Status: <strong>{draftIsValid ? "VALID" : `INVALID (keeping ${lastValidSidc})`}</strong>
          </span>
          <span>{inspected.affiliation}</span>
          <span>{inspected.domain}</span>
          <span>{inspected.echelon}</span>
          <span>{inspected.frameShape}</span>
          <span>{inspected.fillColorHex}</span>
        </div>
      </div>
    </section>
  );
}
