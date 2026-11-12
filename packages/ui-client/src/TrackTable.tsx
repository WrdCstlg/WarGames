import React, { useEffect, useState } from "react";
import type { ScaleTierName } from "@polemos/schemas";
import {
  describeSidc2525e,
  isValidSidc2525e,
  renderSidc2525eSvg,
} from "@polemos/symbology-msdl";
import type { SessionRoleName } from "./GatewayClient.js";
import { getVisibleRosterForRole, type TacticalTrackEntry } from "./tacticalRoster.js";

export { getVisibleRosterForRole, type TacticalTrackEntry };

const DEFAULT_SIDC = "10031000161211000000";
const svgUri = (sidc: string, tier: ScaleTierName): string =>
  `data:image/svg+xml;utf8,${encodeURIComponent(renderSidc2525eSvg(sidc, tier))}`;

export interface TrackTableProps {
  readonly role: SessionRoleName;
  readonly scaleTier: ScaleTierName;
  readonly selectedTrackId: number;
  readonly onSelectTrack: (entry: TacticalTrackEntry) => void;
  readonly resetSignal: number;
}

export function TrackTable(props: TrackTableProps): React.JSX.Element {
  const { role, scaleTier, selectedTrackId, onSelectTrack, resetSignal } = props;
  const visible = getVisibleRosterForRole(role);
  const [sidcDraft, setSidcDraft] = useState<string>(DEFAULT_SIDC);
  const [validSidc, setValidSidc] = useState<string>(DEFAULT_SIDC);

  useEffect(() => {
    setSidcDraft(DEFAULT_SIDC);
    setValidSidc(DEFAULT_SIDC);
  }, [resetSignal]);

  const isOk = isValidSidc2525e(sidcDraft);
  const activeSidc = isOk ? sidcDraft : validSidc;
  const desc = describeSidc2525e(activeSidc, scaleTier);

  const onSidc = (v: string): void => {
    const up = v.toUpperCase();
    setSidcDraft(up);
    if (isValidSidc2525e(up)) setValidSidc(up);
  };

  return (
    <section className="c4-card" aria-labelledby="roster-h">
      <div className="c4-split">
        <h2 id="roster-h" className="c4-h2">
          MIL-STD-2525E Track Roster ({visible.length} visible)
        </h2>
        <span className="c4-badge c4-badge-ok">
          {role === "WhiteCellAdjudicator" ? "Adjudicator View" : "SL-13 Filtered"}
        </span>
      </div>

      <div className="c4-table-wrap">
        <table className="c4-table">
          <thead>
            <tr>
              <th scope="col">2525E</th>
              <th scope="col">ID / Callsign</th>
              <th scope="col">Domain / Echelon</th>
              <th scope="col">WGS-84</th>
              <th scope="col">CEP</th>
              <th scope="col">Pick</th>
            </tr>
          </thead>
          <tbody>
            {visible.map((t) => {
              const d = describeSidc2525e(t.sidc, scaleTier);
              const sel = t.id === selectedTrackId;
              return (
                <tr key={t.id} className={sel ? "c4-row-selected" : undefined}>
                  <td>
                    <img src={svgUri(t.sidc, scaleTier)} alt={d.affiliation} width={38} height={38} />
                  </td>
                  <td>
                    <strong>#{t.id}</strong> {t.callsign}
                    <div className="c4-sub">{t.src} | {t.scale}</div>
                  </td>
                  <td>
                    {d.domain} / {d.echelon}
                    <div className="c4-sub">{d.affiliation}</div>
                  </td>
                  <td>
                    {t.pos.lat_deg.toFixed(3)}N, {t.pos.lon_deg.toFixed(3)}E
                    <div className="c4-sub">Alt {t.pos.alt_m}m</div>
                  </td>
                  <td>
                    {t.conf}%<div className="c4-sub">{t.cep}m</div>
                  </td>
                  <td>
                    <button
                      type="button"
                      className={sel ? "c4-btn c4-btn-primary" : "c4-btn"}
                      onClick={() => {
                        onSelectTrack(t);
                        onSidc(t.sidc);
                      }}
                    >
                      {sel ? "Active" : "Select"}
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
          <img src={svgUri(activeSidc, scaleTier)} alt={activeSidc} width={42} height={42} />
          <div className="c4-field">
            <label className="c4-label" htmlFor="sidc-in">2525E SIDC Inspector</label>
            <input id="sidc-in" className="c4-input" type="text" value={sidcDraft} onChange={(e) => onSidc(e.target.value)} aria-invalid={!isOk} />
          </div>
          <button type="button" className="c4-btn" onClick={() => onSidc(DEFAULT_SIDC)}>Reset</button>
        </div>
        <div className="c4-kv" role="status">
          <strong>{isOk ? "VALID" : "INVALID"}</strong>
          <span>{desc.affiliation}</span>
          <span>{desc.domain}</span>
          <span>{desc.echelon}</span>
          <span>{desc.frameShape}</span>
        </div>
      </div>
    </section>
  );
}
