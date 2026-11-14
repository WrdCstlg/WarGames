import type { FlashpointDyadDto } from "./coalitionApi.js";

export interface RosterSnapshot {
  readonly focusIso3: string;
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly autoIso3: readonly string[];
  readonly mode: "auto" | "edited";
  readonly basis: string;
}

export interface PendingSuggestion {
  readonly kind: "SUGGEST_FOCUS" | "FLASHPOINT" | "RESTORE" | "AUTO_SOLVE_ALL";
  readonly label: string;
  readonly focusIso3: string;
  readonly preset?: FlashpointDyadDto;
}

export interface RosterState extends RosterSnapshot {
  readonly lastSuggestion: RosterSnapshot | null;
  readonly pendingConfirm: PendingSuggestion | null;
  readonly pauseNotice: string;
  readonly history: readonly RosterSnapshot[];
  readonly completeAlliesNonce: number;
  readonly activeRequestSeq: number;
  readonly rosterErrorCode: string | null;
}

export type RosterAction =
  | { readonly type: "ADD_COUNTRY"; readonly side: "A" | "B" | "N"; readonly iso3: string; readonly knownIso3?: ReadonlySet<string> }
  | { readonly type: "REMOVE_COUNTRY"; readonly iso3: string }
  | { readonly type: "ASSIGN_SIDE"; readonly iso3: string; readonly target: "A" | "B" | "N" | "NONE"; readonly knownIso3?: ReadonlySet<string> }
  | { readonly type: "MAKE_LEAD"; readonly side: "A" | "B"; readonly iso3: string }
  | { readonly type: "ADD_BLOC"; readonly side: "A" | "B"; readonly members: readonly string[]; readonly knownIso3: ReadonlySet<string> }
  | { readonly type: "SWAP_SIDES" }
  | { readonly type: "REQUEST_SUGGEST_FOCUS"; readonly iso3: string; readonly countryName?: string }
  | { readonly type: "REQUEST_FLASHPOINT"; readonly preset: FlashpointDyadDto }
  | { readonly type: "REQUEST_RESTORE_SUGGESTION" }
  | { readonly type: "REQUEST_AUTO_SOLVE_ALL" }
  | { readonly type: "CONFIRM_REPLACE" }
  | { readonly type: "CANCEL_CONFIRM" }
  | { readonly type: "DISMISS_NOTICE" }
  | { readonly type: "UNDO" }
  | { readonly type: "REQUEST_COMPLETE_ALLIES" }
  | { readonly type: "BUMP_REQUEST_SEQ"; readonly requestSeq: number }
  | { readonly type: "APPLY_AUTO_PLAN"; readonly requestSeq: number; readonly sideA: readonly string[]; readonly sideB: readonly string[]; readonly neutrals: readonly string[]; readonly basis: string; readonly fromCompleteAllies?: boolean }
  | { readonly type: "MARK_ROSTER_INCOMPLETE" };

const PAUSE_MSG = "You edited the suggested parties, so auto-select for parties is paused. Theater, forces, and run settings stay automatic.";

const toSnapshot = (s: RosterSnapshot): RosterSnapshot => ({
  focusIso3: s.focusIso3, sideA: [...s.sideA], sideB: [...s.sideB], neutrals: [...s.neutrals], autoIso3: [...s.autoIso3], mode: s.mode, basis: s.basis,
});
const pushHistory = (h: readonly RosterSnapshot[], snap: RosterSnapshot): readonly RosterSnapshot[] => [...h.slice(-34), toSnapshot(snap)];
const without = (list: readonly string[], iso: string): string[] => list.filter((x) => x !== iso);

const DEFAULT_SNAP: RosterSnapshot = {
  focusIso3: "USA", sideA: ["USA", "POL", "LTU"], sideB: ["RUS", "BLR"], neutrals: ["FIN"],
  autoIso3: ["USA", "POL", "LTU", "RUS", "BLR", "FIN"], mode: "auto", basis: "flashpoint suwalki_baltic",
};

export const INITIAL_ROSTER_STATE: RosterState = {
  ...DEFAULT_SNAP, lastSuggestion: DEFAULT_SNAP, pendingConfirm: null, pauseNotice: "",
  history: [], completeAlliesNonce: 0, activeRequestSeq: 1, rosterErrorCode: null,
};

function applyConfirmedSuggestion(state: RosterState, p: PendingSuggestion): RosterState {
  const hist = state.sideA.length + state.sideB.length + state.neutrals.length > 0 ? pushHistory(state.history, state) : state.history;
  if (p.kind === "FLASHPOINT" && p.preset) {
    const fp = p.preset;
    const snap: RosterSnapshot = {
      focusIso3: fp.side_a_hint[0] ?? state.focusIso3, sideA: [...fp.side_a_hint], sideB: [...fp.side_b_hint],
      neutrals: [...fp.neutral_hint], autoIso3: [...fp.side_a_hint, ...fp.side_b_hint, ...fp.neutral_hint],
      mode: "auto", basis: `flashpoint ${fp.dyad_id}`,
    };
    return { ...state, ...snap, lastSuggestion: snap, history: hist, pendingConfirm: null, pauseNotice: "", activeRequestSeq: state.activeRequestSeq + 1, rosterErrorCode: null };
  }
  if (p.kind === "RESTORE" && state.lastSuggestion) {
    return { ...state, ...toSnapshot(state.lastSuggestion), history: hist, pendingConfirm: null, pauseNotice: "", activeRequestSeq: state.activeRequestSeq + 1, rosterErrorCode: null };
  }
  return {
    ...state, focusIso3: p.focusIso3, mode: "auto", basis: `auto-select around ${p.focusIso3}`,
    history: hist, pendingConfirm: null, pauseNotice: "", activeRequestSeq: state.activeRequestSeq + 1, rosterErrorCode: null,
  };
}

function gateOrApplySuggestion(state: RosterState, p: PendingSuggestion): RosterState {
  const count = state.sideA.length + state.sideB.length + state.neutrals.length;
  if (state.mode === "edited" && count > 0) {
    return { ...state, pendingConfirm: p };
  }
  return applyConfirmedSuggestion(state, p);
}

function recordManualEdit(prev: RosterState, nextLists: { sideA: readonly string[]; sideB: readonly string[]; neutrals: readonly string[]; autoIso3: readonly string[] }): RosterState {
  const wasAuto = prev.mode === "auto" && prev.sideA.length + prev.sideB.length > 0;
  return {
    ...prev,
    ...nextLists,
    mode: "edited",
    history: pushHistory(prev.history, prev),
    pendingConfirm: null,
    pauseNotice: wasAuto ? PAUSE_MSG : prev.pauseNotice,
    activeRequestSeq: prev.activeRequestSeq + 1,
    rosterErrorCode: nextLists.sideA.length === 0 || nextLists.sideB.length === 0 ? "ROSTER_INCOMPLETE" : null,
  };
}

export function applyRosterAction(state: RosterState, action: RosterAction): RosterState {
  switch (action.type) {
    case "ADD_COUNTRY": {
      const iso = action.iso3.trim().toUpperCase();
      if (!iso || (action.knownIso3 && action.knownIso3.size > 0 && !action.knownIso3.has(iso))) return state;
      const curList = action.side === "A" ? state.sideA : action.side === "B" ? state.sideB : state.neutrals;
      if (curList.includes(iso)) return state;
      const a = without(state.sideA, iso), b = without(state.sideB, iso), n = without(state.neutrals, iso);
      return recordManualEdit(state, {
        sideA: action.side === "A" ? [...a, iso] : a,
        sideB: action.side === "B" ? [...b, iso] : b,
        neutrals: action.side === "N" ? [...n, iso] : n,
        autoIso3: without(state.autoIso3, iso),
      });
    }
    case "REMOVE_COUNTRY": {
      const iso = action.iso3.trim().toUpperCase();
      if (!state.sideA.includes(iso) && !state.sideB.includes(iso) && !state.neutrals.includes(iso)) return state;
      return recordManualEdit(state, {
        sideA: without(state.sideA, iso),
        sideB: without(state.sideB, iso),
        neutrals: without(state.neutrals, iso),
        autoIso3: without(state.autoIso3, iso),
      });
    }
    case "ASSIGN_SIDE":
      if (action.target === "NONE") return applyRosterAction(state, { type: "REMOVE_COUNTRY", iso3: action.iso3 });
      return applyRosterAction(state, { type: "ADD_COUNTRY", side: action.target, iso3: action.iso3, ...(action.knownIso3 ? { knownIso3: action.knownIso3 } : {}) });
    case "MAKE_LEAD": {
      const iso = action.iso3.trim().toUpperCase();
      const list = action.side === "A" ? state.sideA : state.sideB;
      if (!list.includes(iso) || list[0] === iso) return state;
      const next = [iso, ...without(list, iso)];
      return recordManualEdit(state, {
        sideA: action.side === "A" ? next : state.sideA,
        sideB: action.side === "B" ? next : state.sideB,
        neutrals: state.neutrals,
        autoIso3: without(state.autoIso3, iso),
      });
    }
    case "ADD_BLOC": {
      const cur = action.side === "A" ? state.sideA : state.sideB;
      const fresh = action.members.map((m) => m.trim().toUpperCase()).filter((m) => m && (action.knownIso3.size === 0 || action.knownIso3.has(m)) && !cur.includes(m));
      if (fresh.length === 0) return state;
      let a = [...state.sideA], b = [...state.sideB], n = [...state.neutrals], au = [...state.autoIso3];
      for (const m of fresh) { a = without(a, m); b = without(b, m); n = without(n, m); au = without(au, m); }
      if (action.side === "A") a.push(...fresh); else b.push(...fresh);
      return recordManualEdit(state, { sideA: a, sideB: b, neutrals: n, autoIso3: au });
    }
    case "SWAP_SIDES":
      return recordManualEdit(state, { sideA: [...state.sideB], sideB: [...state.sideA], neutrals: [...state.neutrals], autoIso3: [...state.autoIso3] });
    case "REQUEST_SUGGEST_FOCUS": {
      const iso = action.iso3.trim().toUpperCase();
      const cnt = state.sideA.length + state.sideB.length + state.neutrals.length;
      const nm = action.countryName ?? iso;
      return gateOrApplySuggestion(state, { kind: "SUGGEST_FOCUS", focusIso3: iso, label: `Replace your ${cnt} chosen ${cnt === 1 ? "party" : "parties"} with the suggestion for ${nm}?` });
    }
    case "REQUEST_FLASHPOINT": {
      const cnt = state.sideA.length + state.sideB.length + state.neutrals.length;
      return gateOrApplySuggestion(state, { kind: "FLASHPOINT", focusIso3: action.preset.side_a_hint[0] ?? "USA", preset: action.preset, label: `Replace your ${cnt} chosen ${cnt === 1 ? "party" : "parties"} with flashpoint ${action.preset.theater_ref.replace(/_/g, " ")}?` });
    }
    case "REQUEST_RESTORE_SUGGESTION": {
      if (!state.lastSuggestion) return state;
      const cnt = state.sideA.length + state.sideB.length + state.neutrals.length;
      return gateOrApplySuggestion(state, { kind: "RESTORE", focusIso3: state.lastSuggestion.focusIso3, label: `Replace your ${cnt} chosen ${cnt === 1 ? "party" : "parties"} with the last auto-selected suggestion?` });
    }
    case "REQUEST_AUTO_SOLVE_ALL": {
      const cnt = state.sideA.length + state.sideB.length + state.neutrals.length;
      return gateOrApplySuggestion(state, { kind: "AUTO_SOLVE_ALL", focusIso3: state.focusIso3, label: `Replace your ${cnt} chosen ${cnt === 1 ? "party" : "parties"} and auto-solve all scenario selections?` });
    }
    case "CONFIRM_REPLACE":
      return state.pendingConfirm ? applyConfirmedSuggestion(state, state.pendingConfirm) : state;
    case "CANCEL_CONFIRM":
      return { ...state, pendingConfirm: null };
    case "DISMISS_NOTICE":
      return { ...state, pauseNotice: "" };
    case "UNDO": {
      const prev = state.history[state.history.length - 1];
      if (!prev) return state;
      return { ...state, ...toSnapshot(prev), history: state.history.slice(0, -1), pendingConfirm: null, pauseNotice: "", activeRequestSeq: state.activeRequestSeq + 1, rosterErrorCode: prev.sideA.length === 0 || prev.sideB.length === 0 ? "ROSTER_INCOMPLETE" : null };
    }
    case "REQUEST_COMPLETE_ALLIES":
      if (state.sideA.length === 0 && state.sideB.length === 0) return state;
      return { ...state, pendingConfirm: null, completeAlliesNonce: state.completeAlliesNonce + 1, activeRequestSeq: state.activeRequestSeq + 1 };
    case "BUMP_REQUEST_SEQ":
      return { ...state, activeRequestSeq: Math.max(state.activeRequestSeq, action.requestSeq) };
    case "APPLY_AUTO_PLAN": {
      if (action.requestSeq < state.activeRequestSeq || state.pendingConfirm !== null) return state;
      if (action.fromCompleteAllies) {
        const userSet = new Set([...state.sideA, ...state.sideB, ...state.neutrals].filter((x) => !state.autoIso3.includes(x)));
        const allIncoming = [...action.sideA, ...action.sideB, ...action.neutrals];
        const nextAuto = allIncoming.filter((x) => !userSet.has(x));
        return { ...state, sideA: [...action.sideA], sideB: [...action.sideB], neutrals: [...action.neutrals], autoIso3: nextAuto, mode: "edited", basis: action.basis, history: pushHistory(state.history, state), rosterErrorCode: null };
      }
      if (state.mode !== "auto") return { ...state, rosterErrorCode: null };
      const all = [...action.sideA, ...action.sideB, ...action.neutrals];
      const snap: RosterSnapshot = { focusIso3: state.focusIso3, sideA: [...action.sideA], sideB: [...action.sideB], neutrals: [...action.neutrals], autoIso3: all, mode: "auto", basis: action.basis };
      return { ...state, ...snap, lastSuggestion: snap, rosterErrorCode: null };
    }
    case "MARK_ROSTER_INCOMPLETE":
      return { ...state, rosterErrorCode: "ROSTER_INCOMPLETE" };
  }
}
