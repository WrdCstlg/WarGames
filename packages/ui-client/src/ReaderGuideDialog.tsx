import React, { useEffect, useRef, useState } from "react";
import { useDialogFocusTrap } from "./CountryCombobox.js";

interface GuideSection {
  readonly title: string;
  readonly intro?: string;
  readonly items: readonly { readonly term: string; readonly text: string }[];
}

interface GuideDoc {
  readonly title: string;
  readonly sections: readonly GuideSection[];
}

export interface ReaderGuideDialogProps {
  readonly open: boolean;
  readonly onClose: () => void;
}

/** Reader's guide loaded from the bundled static asset `/reader-guide.json` (no script cost, D-036). */
export function ReaderGuideDialog({ open, onClose }: ReaderGuideDialogProps): React.JSX.Element | null {
  const ref = useRef<HTMLDivElement | null>(null);
  const [doc, setDoc] = useState<GuideDoc | null>(null);
  const [failed, setFailed] = useState(false);
  useDialogFocusTrap(open, onClose, ref);
  useEffect(() => {
    if (!open || doc) return;
    fetch("/reader-guide.json")
      .then((r) => r.json() as Promise<GuideDoc>)
      .then(setDoc)
      .catch(() => setFailed(true));
  }, [open, doc]);
  if (!open) return null;

  return (
    <div className="wg-modal-backdrop" onClick={onClose} role="presentation">
      <div
        ref={ref} tabIndex={-1} className="wg-drawer-panel wg-guide" role="dialog" aria-modal="true"
        aria-labelledby="wg-guide-h" onClick={(e) => e.stopPropagation()}
      >
        <div className="wg-sec-hdr">
          <h2 id="wg-guide-h" className="wg-brief-h">{doc?.title ?? "Reader's guide"}</h2>
          <button type="button" className="wg-btn" onClick={onClose}>Close</button>
        </div>
        {failed && <p role="alert" className="wg-guide-p">The guide could not be loaded.</p>}
        {doc?.sections.map((s) => (
          <section key={s.title} className="wg-box">
            <h3 className="wg-card-title wg-brief-h">{s.title}</h3>
            {s.intro && <p className="wg-guide-p">{s.intro}</p>}
            <dl className="wg-brief-dl">
              {s.items.map((it) => (
                <React.Fragment key={it.term}>
                  <dt>{it.term}</dt>
                  <dd>{it.text}</dd>
                </React.Fragment>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </div>
  );
}
