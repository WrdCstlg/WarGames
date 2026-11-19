import React, { useEffect, useId, useMemo, useRef, useState } from "react";
import type { CountryProfileDto } from "@polemos/schemas";
import type { AllianceHintDto } from "./coalitionApi.js";
import { ALLIANCE_BLOC_PRESETS } from "./forceBranchCatalog.js";

export interface RosterFeedbackMsg {
  readonly level: "err" | "warn" | "info";
  readonly text: string;
}

export const ALLIANCE_MENU_ITEMS = [
  ...ALLIANCE_BLOC_PRESETS,
  { id: "US_JPN_TREATY", label: "US-Japan Treaty", members: ["USA", "JPN"] },
  { id: "US_KOR_TREATY", label: "US-ROK Treaty", members: ["USA", "KOR"] },
  { id: "US_PHL_MDT", label: "US-Philippines MDT", members: ["USA", "PHL"] },
] as const;

export function computeRosterMessages(
  sideA: readonly string[],
  sideB: readonly string[],
  byIso: ReadonlyMap<string, CountryProfileDto>,
  allianceHints: readonly AllianceHintDto[],
  rosterErrorCode: string | null,
): readonly RosterFeedbackMsg[] {
  const msgs: RosterFeedbackMsg[] = [];
  if (sideA.length === 0) msgs.push({ level: "err", text: "Side A has no countries. Add at least one country before launching." });
  if (sideB.length === 0) msgs.push({ level: "err", text: "Side B has no countries. Add at least one country before launching." });
  if (rosterErrorCode === "ROSTER_INCOMPLETE" && sideA.length > 0 && sideB.length > 0) {
    msgs.push({ level: "err", text: "Roster incomplete: each side requires at least one sovereign state." });
  }
  const setA = new Set(sideA);
  const setB = new Set(sideB);
  const seenPairs = new Set<string>();
  for (const h of allianceHints) {
    if (!h.defense_pact) continue;
    const opposed = (setA.has(h.iso3_a) && setB.has(h.iso3_b)) || (setA.has(h.iso3_b) && setB.has(h.iso3_a));
    const key = [h.iso3_a, h.iso3_b].sort().join(":");
    if (opposed && !seenPairs.has(key)) {
      seenPairs.add(key);
      const n1 = byIso.get(h.iso3_a)?.name ?? h.iso3_a;
      const n2 = byIso.get(h.iso3_b)?.name ?? h.iso3_b;
      msgs.push({ level: "warn", text: `${n1} and ${n2} share a defense pact (${h.source_id}) and are on opposite sides. Allowed for what-if scenarios.` });
    }
  }
  for (const bl of ALLIANCE_MENU_ITEMS) {
    const aHit = bl.members.find((m) => setA.has(m));
    const bHit = bl.members.find((m) => setB.has(m));
    if (aHit && bHit) {
      const key = [aHit, bHit].sort().join(":");
      if (!seenPairs.has(key)) {
        seenPairs.add(key);
        const n1 = byIso.get(aHit)?.name ?? aHit;
        const n2 = byIso.get(bHit)?.name ?? bHit;
        msgs.push({ level: "warn", text: `${n1} and ${n2} share alliance commitments (${bl.label}) and are on opposite sides. Allowed for what-if scenarios.` });
      }
    }
  }
  const nuc = (iso: string) => {
    const p = byIso.get(iso)?.deterrence_posture.posture;
    return p === "IndependentDeterrent" || p === "ExtendedUmbrella";
  };
  if (sideA.some(nuc) && sideB.some(nuc)) {
    msgs.push({ level: "info", text: "Both sides include nuclear-backed states, so the escalation rule applies: a side that loses past its existential threshold will not concede." });
  }
  return msgs.slice(0, 5);
}

export function useDialogFocusTrap(
  open: boolean,
  onClose: () => void,
  containerRef: React.RefObject<HTMLElement | null>,
): void {
  // Callers pass a fresh onClose every render. Holding it in a ref keeps the trap from re-arming on each
  // live-simulation refresh, which used to pull focus out of whatever field the user was typing in (D-037).
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    if (!open) return undefined;
    const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const root = containerRef.current;
    const getFocusable = () =>
      root
        ? Array.from(
            root.querySelectorAll<HTMLElement>(
              'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
            ),
          )
        : [];
    const first = getFocusable()[0] ?? root;
    first?.focus();
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") { ev.stopPropagation(); closeRef.current(); return; }
      if (ev.key !== "Tab") return;
      const list = getFocusable();
      if (list.length === 0) return;
      const head = list[0]!, tail = list[list.length - 1]!;
      if (ev.shiftKey && document.activeElement === head) { ev.preventDefault(); tail.focus(); }
      else if (!ev.shiftKey && document.activeElement === tail) { ev.preventDefault(); head.focus(); }
    };
    globalThis.addEventListener("keydown", onKey);
    return () => {
      globalThis.removeEventListener("keydown", onKey);
      prevFocus?.focus();
    };
  }, [open, containerRef]);
}

export interface CountryComboboxProps {
  readonly countries: readonly CountryProfileDto[];
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly placeholder: string;
  readonly ariaLabel: string;
  readonly selectedIso3?: string;
  readonly excludeList?: readonly string[];
  readonly onPick: (iso3: string, name: string) => void;
}

export function CountryCombobox(p: CountryComboboxProps): React.JSX.Element {
  const listId = useId();
  const byIso = useMemo(() => new Map(p.countries.map((c) => [c.iso3, c])), [p.countries]);
  const selectedLabel = p.selectedIso3 ? `${byIso.get(p.selectedIso3)?.name ?? p.selectedIso3} (${p.selectedIso3})` : "";
  const [query, setQuery] = useState(selectedLabel);
  const [open, setOpen] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);

  useEffect(() => {
    if (p.selectedIso3 !== undefined && !open) setQuery(selectedLabel);
  }, [p.selectedIso3, selectedLabel, open]);

  const excl = useMemo(() => new Set(p.excludeList ?? []), [p.excludeList]);
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    return p.countries
      .filter((c) => !excl.has(c.iso3))
      .filter((c) => !q || c.name.toLowerCase().includes(q) || c.iso3.toLowerCase().includes(q) || c.region.toLowerCase().includes(q))
      .slice(0, 12);
  }, [p.countries, excl, query]);

  const whereOf = (iso: string) =>
    p.sideA.includes(iso) ? "Side A" : p.sideB.includes(iso) ? "Side B" : p.neutrals.includes(iso) ? "Neutral" : "";

  const pick = (c: CountryProfileDto) => {
    p.onPick(c.iso3, c.name);
    setOpen(false);
    setQuery(p.selectedIso3 !== undefined ? `${c.name} (${c.iso3})` : "");
  };

  return (
    <div className="wg-combo">
      <input
        type="text"
        role="combobox"
        aria-label={p.ariaLabel}
        aria-autocomplete="list"
        aria-expanded={open && matches.length > 0}
        aria-controls={listId}
        aria-activedescendant={open && matches[activeIdx] ? `${listId}-opt-${activeIdx}` : undefined}
        className="wg-combo-input"
        placeholder={p.placeholder}
        value={query}
        onFocus={() => { if (p.selectedIso3 !== undefined) setQuery(""); setOpen(true); setActiveIdx(0); }}
        onBlur={() => globalThis.setTimeout(() => { setOpen(false); if (p.selectedIso3 !== undefined) setQuery(selectedLabel); }, 130)}
        onChange={(e) => { setQuery(e.target.value); setOpen(true); setActiveIdx(0); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); setActiveIdx((i) => Math.min(i + 1, Math.max(0, matches.length - 1))); }
          else if (e.key === "ArrowUp") { e.preventDefault(); setActiveIdx((i) => Math.max(0, i - 1)); }
          else if (e.key === "Enter" && open && matches[activeIdx]) { e.preventDefault(); pick(matches[activeIdx]!); }
          else if (e.key === "Escape") { setOpen(false); if (p.selectedIso3 !== undefined) setQuery(selectedLabel); }
        }}
      />
      {open && matches.length > 0 && (
        <div id={listId} role="listbox" className="wg-combo-list">
          {matches.map((c, idx) => {
            const w = whereOf(c.iso3);
            return (
              <div
                key={c.iso3}
                id={`${listId}-opt-${idx}`}
                role="option"
                aria-selected={idx === activeIdx}
                className={idx === activeIdx ? "wg-combo-opt wg-combo-opt-act" : "wg-combo-opt"}
                onMouseDown={(e) => { e.preventDefault(); pick(c); }}
              >
                <span><strong>{c.name}</strong> <code className="wg-mono">{c.iso3}</code></span>
                <span className="wg-combo-meta">{c.region}{w ? ` -- now ${w}` : ""}</span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
