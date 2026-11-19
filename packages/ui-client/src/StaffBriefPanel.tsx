import React from "react";
import { briefToText, type StaffBrief } from "./staffBriefModel.js";

export interface StaffBriefPanelProps {
  readonly title: string;
  readonly brief: StaffBrief;
  readonly onToast: (msg: string) => void;
  readonly onOpenGuide: () => void;
}

/** Bottom-line-up-front staff summary. Prints cleanly and copies as plain text for a brief or message. */
export function StaffBriefPanel({ title, brief, onToast, onOpenGuide }: StaffBriefPanelProps): React.JSX.Element {
  const copy = () => {
    navigator.clipboard.writeText(briefToText(title, brief)).then(
      () => onToast("Commander's summary copied as text."),
      () => onToast("Copy was blocked. Use Print or save as PDF instead."),
    );
  };
  return (
    <section className={`wg-brief wg-verdict-${brief.tone}`} aria-labelledby="wg-brief-h">
      <div className="wg-sec-hdr">
        <h2 id="wg-brief-h" className="wg-brief-h">Commander's summary: {title}</h2>
        <div className="wg-controls wg-no-print">
          <button type="button" className="wg-btn-xs" onClick={copy}>Copy as text</button>
          <button type="button" className="wg-btn-xs" onClick={() => window.print()}>Print or save as PDF</button>
          <button type="button" className="wg-btn-xs wg-chip-on" onClick={onOpenGuide}>How to read this</button>
        </div>
      </div>
      <p className="wg-bluf"><strong>BLUF:</strong> {brief.bluf}</p>
      <dl className="wg-brief-dl">
        {brief.lines.map((l) => (
          <React.Fragment key={l.head}>
            <dt>{l.head}</dt>
            <dd>{l.body}</dd>
          </React.Fragment>
        ))}
      </dl>
    </section>
  );
}
