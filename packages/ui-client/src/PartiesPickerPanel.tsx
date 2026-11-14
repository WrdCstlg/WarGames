import React, { useEffect, useMemo, useState } from "react";
import type { CountryProfileDto } from "@polemos/schemas";
import type { AllianceHintDto, FlashpointDyadDto } from "./coalitionApi.js";
import { ALLIANCE_MENU_ITEMS, CountryCombobox, computeRosterMessages } from "./CountryCombobox.js";
import type { RosterAction, RosterState } from "./rosterReducer.js";

export interface PartiesPickerPanelProps {
  readonly roster: RosterState;
  readonly asOfYear: number;
  readonly availableYears: readonly number[];
  readonly countries: readonly CountryProfileDto[];
  readonly flashpoints: readonly FlashpointDyadDto[];
  readonly allianceHints: readonly AllianceHintDto[];
  readonly dispatch: React.Dispatch<RosterAction>;
  readonly onYearChange: (yr: number) => void;
  readonly onOpenActorsModal: () => void;
}

const fmtTroops = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : `${Math.round(n / 1e3)}k`);
const fmtUsd = (n: number) => (n >= 1e12 ? `$${(n / 1e12).toFixed(2)}T` : `$${(n / 1e9).toFixed(0)}B`);

export function PartiesPickerPanel(p: PartiesPickerPanelProps): React.JSX.Element {
  const { roster, dispatch } = p;
  const [suggestIso, setSuggestIso] = useState(roster.focusIso3);
  const [blocMenuSide, setBlocMenuSide] = useState<"A" | "B" | null>(null);
  const [expandA, setExpandA] = useState(false);
  const [expandB, setExpandB] = useState(false);

  useEffect(() => { setSuggestIso(roster.focusIso3); }, [roster.focusIso3]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.shiftKey && tag !== "INPUT" && tag !== "TEXTAREA" && tag !== "SELECT") {
        e.preventDefault();
        dispatch({ type: "UNDO" });
      }
    };
    globalThis.addEventListener("keydown", onKey);
    return () => globalThis.removeEventListener("keydown", onKey);
  }, [dispatch]);

  const byIso = useMemo(() => new Map(p.countries.map((c) => [c.iso3, c])), [p.countries]);
  const knownIso3 = useMemo(() => new Set(p.countries.map((c) => c.iso3)), [p.countries]);
  const autoSet = useMemo(() => new Set(roster.autoIso3), [roster.autoIso3]);
  const msgs = useMemo(
    () => computeRosterMessages(roster.sideA, roster.sideB, byIso, p.allianceHints, roster.rosterErrorCode),
    [roster.sideA, roster.sideB, byIso, p.allianceHints, roster.rosterErrorCode],
  );

  const sumSide = (isos: readonly string[]) => {
    let troops = 0, milex = 0;
    for (const i of isos) {
      const c = byIso.get(i);
      if (c) { troops += c.military_capability.active_personnel.value; milex += c.military_capability.military_expenditure_usd?.value ?? 0; }
    }
    return { troops, milex };
  };

  const renderSideCard = (side: "A" | "B") => {
    const list = side === "A" ? roster.sideA : roster.sideB;
    const expanded = side === "A" ? expandA : expandB;
    const setExp = side === "A" ? setExpandA : setExpandB;
    const shown = list.length > 8 && !expanded ? list.slice(0, 8) : list;
    const st = sumSide(list);
    return (
      <div className={side === "A" ? "wg-party-side wg-party-side-a" : "wg-party-side wg-party-side-b"}>
        <div className="wg-party-side-hdr">
          <div className="wg-controls">
            <span className={side === "A" ? "wg-glyph-a" : "wg-glyph-b"} aria-hidden="true">{side}</span>
            <strong>Side {side}</strong>
            <span className="wg-muted">({list.length})</span>
          </div>
          <span className="wg-muted">{fmtTroops(st.troops)} active, {fmtUsd(st.milex)}</span>
        </div>
        <div className="wg-roster-chips">
          {list.length === 0 && <span className="wg-muted">No countries yet. Add at least one below.</span>}
          {shown.map((iso, idx) => {
            const c = byIso.get(iso);
            const isAuto = autoSet.has(iso);
            const isNuc = c?.deterrence_posture.posture === "IndependentDeterrent";
            return (
              <span key={iso} className={side === "A" ? "wg-country-pill wg-pill-blue" : "wg-country-pill wg-pill-red"}>
                <button type="button" className={idx === 0 ? "wg-lead-star wg-lead-star-on" : "wg-lead-star"} aria-pressed={idx === 0}
                  aria-label={idx === 0 ? `${c?.name ?? iso} is lead nation` : `Make ${c?.name ?? iso} lead nation for Side ${side}`}
                  title={idx === 0 ? "Lead nation" : "Click to make lead nation"} onClick={() => dispatch({ type: "MAKE_LEAD", side, iso3: iso })}
                >{idx === 0 ? "\u2605" : "\u2606"}</button>
                <span>{c?.name ?? iso}</span>
                <code className="wg-mono">{iso}</code>
                {isNuc && <span className="wg-tag-nuc" title="Independent nuclear deterrent">NUC</span>}
                <span className={isAuto ? "wg-prov-auto" : "wg-prov-yours"}>{isAuto ? "auto" : "yours"}</span>
                <button type="button" className="wg-chip-rm" aria-label={`Remove ${c?.name ?? iso} from Side ${side}`} onClick={() => dispatch({ type: "REMOVE_COUNTRY", iso3: iso })}>&times;</button>
              </span>
            );
          })}
          {list.length > 8 && <button type="button" className="wg-btn-xs" onClick={() => setExp((v) => !v)}>{expanded ? "Collapse list" : `Show all ${list.length}`}</button>}
        </div>
        <div className="wg-party-add-row">
          <CountryCombobox
            countries={p.countries} sideA={roster.sideA} sideB={roster.sideB} neutrals={roster.neutrals}
            excludeList={list} placeholder={`Add a country to Side ${side}...`} ariaLabel={`Add a country to Side ${side}`}
            onPick={(iso) => dispatch({ type: "ADD_COUNTRY", side, iso3: iso, knownIso3 })}
          />
          <div className="wg-bloc-wrap">
            <button type="button" className="wg-btn" aria-expanded={blocMenuSide === side} onClick={() => setBlocMenuSide((cur) => (cur === side ? null : side))}>+ Alliance</button>
            {blocMenuSide === side && (
              <div className="wg-bloc-menu" role="menu">
                {ALLIANCE_MENU_ITEMS.map((bl) => {
                  const valid = bl.members.filter((m) => knownIso3.size === 0 || knownIso3.has(m));
                  const newCnt = valid.filter((m) => !list.includes(m)).length;
                  const moveCnt = valid.filter((m) => (side === "A" ? roster.sideB : roster.sideA).includes(m) || roster.neutrals.includes(m)).length;
                  return (
                    <button
                      key={bl.id} type="button" role="menuitem" className="wg-bloc-opt"
                      onClick={() => { dispatch({ type: "ADD_BLOC", side, members: bl.members, knownIso3 }); setBlocMenuSide(null); }}
                    >
                      <strong>{bl.label}</strong>
                      <span>adds {newCnt}{moveCnt > 0 ? `, moves ${moveCnt}` : ""}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    );
  };

  return (
    <section className="wg-box wg-parties-card" aria-label="Who is fighting">
      <div className="wg-sec-hdr">
        <span className="wg-card-title">Who is fighting?</span>
        <div className="wg-controls">
          <span className={roster.mode === "auto" ? "wg-status-auto" : "wg-status-edited"} title={`Basis: ${roster.basis}`}>
            {roster.mode === "auto" ? "Suggested by auto-select" : "Chosen by you"}
          </span>
          <select aria-label="OSINT Data Year" className="wg-select-sm" value={p.asOfYear} onChange={(e) => p.onYearChange(Number(e.target.value))}>
            {p.availableYears.map((yr) => <option key={yr} value={yr}>{yr === 2021 ? "2021 backcast" : `${yr} data`}</option>)}
          </select>
        </div>
      </div>

      <div className="wg-suggest-box">
        <div className="wg-party-add-row">
          <CountryCombobox
            countries={p.countries} sideA={roster.sideA} sideB={roster.sideB} neutrals={roster.neutrals}
            selectedIso3={suggestIso} placeholder="Suggest a conflict for country..." ariaLabel="Suggest a conflict for country"
            onPick={(iso, name) => { setSuggestIso(iso); dispatch({ type: "REQUEST_SUGGEST_FOCUS", iso3: iso, countryName: name }); }}
          />
          <button
            type="button" className="wg-btn wg-btn-pri"
            onClick={() => dispatch({ type: "REQUEST_SUGGEST_FOCUS", iso3: suggestIso, countryName: byIso.get(suggestIso)?.name ?? suggestIso })}
          >
            Suggest parties
          </button>
        </div>
        <div className="wg-preset-scroll" aria-label="Global flashpoint presets">
          {p.flashpoints.slice(0, 12).map((fp) => (
            <button key={fp.dyad_id} type="button" className="wg-flash-chip" onClick={() => dispatch({ type: "REQUEST_FLASHPOINT", preset: fp })}>
              <strong>{fp.side_a_hint.slice(0, 2).join("+")} vs {fp.side_b_hint.slice(0, 2).join("+")}</strong>
              <span>{fp.theater_ref.replace(/_/g, " ")}</span>
            </button>
          ))}
        </div>
      </div>

      {roster.pendingConfirm ? (
        <div className="wg-confirm-bar" role="alertdialog" aria-labelledby="wg-confirm-msg">
          <p id="wg-confirm-msg">{roster.pendingConfirm.label}</p>
          <div className="wg-controls">
            <button type="button" className="wg-btn wg-btn-warn" onClick={() => dispatch({ type: "CONFIRM_REPLACE" })}>Replace</button>
            <button type="button" className="wg-btn" onClick={() => dispatch({ type: "CANCEL_CONFIRM" })}>Keep my parties</button>
          </div>
        </div>
      ) : roster.mode === "edited" && roster.pauseNotice ? (
        <div className="wg-pause-bar" role="status">
          <span>{roster.pauseNotice}</span>
          <div className="wg-controls">
            {roster.lastSuggestion && (
              <button type="button" className="wg-btn-xs wg-chip-on" onClick={() => dispatch({ type: "REQUEST_RESTORE_SUGGESTION" })}>
                Restore suggestion
              </button>
            )}
            <button type="button" className="wg-btn-xs" onClick={() => dispatch({ type: "DISMISS_NOTICE" })}>Dismiss</button>
          </div>
        </div>
      ) : null}

      {renderSideCard("A")}
      {renderSideCard("B")}

      <details className="wg-neutrals-details">
        <summary>Neutral and buffer states ({roster.neutrals.length})</summary>
        <div className="wg-roster-chips" style={{ marginTop: 6 }}>
          {roster.neutrals.map((iso) => (
            <span key={iso} className="wg-country-pill">
              <span>{byIso.get(iso)?.name ?? iso}</span>
              <code className="wg-mono">{iso}</code>
              <button type="button" className="wg-chip-rm" aria-label={`Remove ${iso} from Neutrals`} onClick={() => dispatch({ type: "REMOVE_COUNTRY", iso3: iso })}>&times;</button>
            </span>
          ))}
        </div>
        <div style={{ marginTop: 6 }}>
          <CountryCombobox
            countries={p.countries} sideA={roster.sideA} sideB={roster.sideB} neutrals={roster.neutrals}
            excludeList={roster.neutrals} placeholder="Add a neutral or buffer state..." ariaLabel="Add a neutral or buffer state"
            onPick={(iso) => dispatch({ type: "ADD_COUNTRY", side: "N", iso3: iso, knownIso3 })}
          />
        </div>
      </details>

      {msgs.length > 0 && (
        <div className="wg-roster-msgs">
          {msgs.map((m, i) => <div key={i} className={`wg-msg wg-msg-${m.level}`}>{m.text}</div>)}
        </div>
      )}

      <div className="wg-party-footer">
        <button type="button" className="wg-btn-xs" onClick={() => dispatch({ type: "SWAP_SIDES" })}>Swap sides</button>
        <button type="button" className="wg-btn-xs" disabled={roster.history.length === 0} onClick={() => dispatch({ type: "UNDO" })} title="Undo last party change (Ctrl+Z)">
          Undo{roster.history.length > 0 ? ` (${roster.history.length})` : ""}
        </button>
        <button type="button" className="wg-btn-xs wg-chip-on" disabled={roster.sideA.length + roster.sideB.length === 0} onClick={() => dispatch({ type: "REQUEST_COMPLETE_ALLIES" })} title="Add treaty allies and buffer neutrals around your pinned countries">
          + Complete with allies
        </button>
        <button type="button" className="wg-btn-xs" onClick={p.onOpenActorsModal}>Browse all 171...</button>
      </div>
    </section>
  );
}
