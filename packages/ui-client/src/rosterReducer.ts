import type { FlashpointDyadDto } from "./coalitionApi.js";

export interface RosterState {
  readonly focusIso3: string;
  readonly sideA: readonly string[];
  readonly sideB: readonly string[];
  readonly neutrals: readonly string[];
  readonly autoBelligerents: boolean;
}

export type RosterAction =
  | { readonly type: "ASSIGN_SIDE"; readonly iso3: string; readonly target: "A" | "B" | "N" | "NONE" }
  | {
      readonly type: "APPLY_BLOC";
      readonly members: readonly string[];
      readonly target: "A" | "B";
      readonly knownIso3: ReadonlySet<string>;
    }
  | { readonly type: "SWAP_SIDES" }
  | { readonly type: "APPLY_PRESET"; readonly preset: FlashpointDyadDto }
  | { readonly type: "SET_FOCUS_ISO3"; readonly iso3: string }
  | { readonly type: "TOGGLE_AUTO_BELLIGERENTS" }
  | { readonly type: "ENABLE_AUTO_BELLIGERENTS" }
  | {
      readonly type: "APPLY_AUTO_PLAN";
      readonly sideA: readonly string[];
      readonly sideB: readonly string[];
      readonly neutrals: readonly string[];
    };

export const INITIAL_ROSTER_STATE: RosterState = {
  focusIso3: "USA",
  sideA: ["USA", "POL", "LTU"],
  sideB: ["RUS", "BLR"],
  neutrals: ["FIN"],
  autoBelligerents: true,
};

export function applyRosterAction(state: RosterState, action: RosterAction): RosterState {
  switch (action.type) {
    case "ASSIGN_SIDE": {
      const { iso3, target } = action;
      return {
        ...state,
        autoBelligerents: false,
        sideA: target === "A" ? [...state.sideA.filter((x) => x !== iso3), iso3] : state.sideA.filter((x) => x !== iso3),
        sideB: target === "B" ? [...state.sideB.filter((x) => x !== iso3), iso3] : state.sideB.filter((x) => x !== iso3),
        neutrals: target === "N" ? [...state.neutrals.filter((x) => x !== iso3), iso3] : state.neutrals.filter((x) => x !== iso3),
      };
    }
    case "APPLY_BLOC": {
      const valid = action.members.filter((x) => action.knownIso3.has(x));
      if (action.target === "A") {
        return {
          ...state,
          autoBelligerents: false,
          sideA: valid,
          sideB: state.sideB.filter((x) => !valid.includes(x)),
        };
      }
      return {
        ...state,
        autoBelligerents: false,
        sideB: valid,
        sideA: state.sideA.filter((x) => !valid.includes(x)),
      };
    }
    case "SWAP_SIDES":
      return {
        ...state,
        autoBelligerents: false,
        sideA: state.sideB,
        sideB: state.sideA,
      };
    case "APPLY_PRESET":
      return {
        ...state,
        autoBelligerents: false,
        focusIso3: action.preset.side_a_hint[0] ?? "USA",
        sideA: action.preset.side_a_hint,
        sideB: action.preset.side_b_hint,
        neutrals: action.preset.neutral_hint,
      };
    case "SET_FOCUS_ISO3":
      return {
        ...state,
        focusIso3: action.iso3,
        autoBelligerents: true,
      };
    case "TOGGLE_AUTO_BELLIGERENTS":
      return {
        ...state,
        autoBelligerents: !state.autoBelligerents,
      };
    case "ENABLE_AUTO_BELLIGERENTS":
      return {
        ...state,
        autoBelligerents: true,
      };
    case "APPLY_AUTO_PLAN":
      if (!state.autoBelligerents) return state;
      return {
        ...state,
        sideA: action.sideA,
        sideB: action.sideB,
        neutrals: action.neutrals,
      };
  }
}
