import React, { useRef } from "react";
import type { SourcedValueDto } from "@polemos/schemas";
import { useDialogFocusTrap } from "./CountryCombobox.js";

export interface InspectedSourceItem {
  readonly label: string;
  readonly unitHint?: string | undefined;
  readonly value: SourcedValueDto;
  readonly competing?:
    | readonly {
        readonly field_key: string;
        readonly estimate: SourcedValueDto;
      }[]
    | undefined;
}

export interface SourceDrawerModalProps {
  readonly item: InspectedSourceItem | null;
  readonly onClose: () => void;
}

export function SourceDrawerModal({ item, onClose }: SourceDrawerModalProps): React.JSX.Element | null {
  const dlgRef = useRef<HTMLDivElement | null>(null);
  useDialogFocusTrap(Boolean(item), onClose, dlgRef);

  if (!item) return null;
  const v = item.value;

  return (
    <div className="wg-modal-backdrop" onClick={onClose} role="presentation">
      <div
        ref={dlgRef}
        tabIndex={-1}
        className="wg-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="wg-src-modal-title"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="wg-sec-hdr">
          <span id="wg-src-modal-title">OSINT Provenance Record // {item.label}</span>
          <button type="button" className="wg-btn" onClick={onClose}>
            Close [Esc]
          </button>
        </div>

        <table className="wg-tbl">
          <caption>Cited open-source provenance and uncertainty interval (GWS-5)</caption>
          <thead>
            <tr>
              <th scope="col">Field</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>Point Estimate</td>
              <td>
                <strong>{v.value.toLocaleString()}</strong> {item.unitHint ?? ""}
              </td>
            </tr>
            <tr>
              <td>Uncertainty Band [Low, High]</td>
              <td>
                [{v.low.toLocaleString()}, {v.high.toLocaleString()}]
              </td>
            </tr>
            <tr>
              <td>Data Tier &amp; Confidence</td>
              <td>
                <span className={v.tier === "MODEL_PRIOR" ? "wg-pill-warn" : "wg-tag"}>
                  {v.tier === "MODEL_PRIOR" ? "[MODEL PRIOR -- Tool Assumption, Rank 0]" : `[${v.tier}]`}
                </span>{" "}
                Confidence: <strong>{v.confidence}</strong>
                {v.tier === "MODEL_PRIOR" ? " (superseded automatically by any empirical observation)" : ""}
              </td>
            </tr>
            <tr>
              <td>Source ID</td>
              <td>{v.source_id}</td>
            </tr>
            <tr>
              <td>Locator / Citation</td>
              <td>{v.locator}</td>
            </tr>
            <tr>
              <td>Retrieved On / Vintage</td>
              <td>
                {v.retrieved_on} {v.as_of_year ? `(as of ${v.as_of_year})` : ""}
              </td>
            </tr>
            {v.notes ? (
              <tr>
                <td>Method Note</td>
                <td>{v.notes}</td>
              </tr>
            ) : null}
          </tbody>
        </table>

        {item.competing && item.competing.length > 0 ? (
          <div className="wg-box">
            <div className="wg-sec-hdr">
              <span>COMPETING ESTIMATES (GWS-8: NEVER SILENTLY AVERAGED)</span>
            </div>
            {item.competing.map((c, idx) => (
              <div key={`${c.field_key}-${idx}`} className="wg-muted">
                [{c.estimate.tier}] {c.field_key}: {c.estimate.value.toLocaleString()} ({c.estimate.source_id} -- {c.estimate.locator})
              </div>
            ))}
          </div>
        ) : null}
      </div>
    </div>
  );
}
