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
  const rows: ReadonlyArray<readonly [string, React.ReactNode]> = [
    ["Point Estimate", <><strong key="p">{v.value.toLocaleString()}</strong> {item.unitHint ?? ""}</>],
    ["Uncertainty Band [Low, High]", `[${v.low.toLocaleString()}, ${v.high.toLocaleString()}]`],
    [
      "Data Tier & Confidence",
      <>
        <span className={v.tier === "MODEL_PRIOR" ? "wg-pill-warn" : "wg-tag"}>
          {v.tier === "MODEL_PRIOR" ? "[MODEL PRIOR -- Tool Assumption / Unverified, Rank 0]" : `[${v.tier}]`}
        </span>{" "}
        Confidence: <strong>{v.confidence}</strong>
        {v.tier === "MODEL_PRIOR" ? " (rank 0 under tier precedence; merged in spanning envelopes)" : ""}
      </>,
    ],
    ["Source ID", v.source_id],
    ["Locator / Citation", v.locator],
    ["Retrieved On / Vintage", `${v.retrieved_on}${v.as_of_year ? ` (as of ${v.as_of_year})` : ""}`],
    ...(v.notes ? ([["Method Note", v.notes]] as const) : []),
  ];

  return (
    <div className="wg-modal-backdrop" onClick={onClose} role="presentation">
      <div
        ref={dlgRef} tabIndex={-1} className="wg-modal" role="dialog" aria-modal="true"
        aria-labelledby="wg-src-modal-title" onClick={(e) => e.stopPropagation()}
      >
        <div className="wg-sec-hdr">
          <span id="wg-src-modal-title">Data Provenance Record // {item.label}</span>
          <button type="button" className="wg-btn" onClick={onClose}>Close [Esc]</button>
        </div>
        <table className="wg-tbl">
          <caption>Provenance record and uncertainty interval (GWS-5)</caption>
          <thead><tr><th scope="col">Field</th><th scope="col">Value</th></tr></thead>
          <tbody>
            {rows.map(([k, val]) => <tr key={k}><td>{k}</td><td>{val}</td></tr>)}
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
