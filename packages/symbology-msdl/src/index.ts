import type { GeoCoordWgs84Dto, ScaleTierName } from "@polemos/schemas";

export type SymbologyStandard = "MIL_STD_2525E" | "STANAG_APP_6E";

export interface Sidc2525eDescriptor {
  readonly sidc: string;
  readonly standard: SymbologyStandard;
  readonly affiliation: "FRIEND" | "HOSTILE" | "NEUTRAL" | "UNKNOWN";
  readonly scaleTier: ScaleTierName;
}

export interface MsdlUnitDescriptor {
  readonly objectHandle: string;
  readonly unitId: number;
  readonly name: string;
  readonly sidc2525e: string;
  readonly locationWgs84: GeoCoordWgs84Dto;
  readonly readinessPct: number;
  readonly cohesionPct: number;
}

const SIDC_2525E_PATTERN = /^[0-9A-Z]{20,30}$/;

/**
 * Validates that a Symbol Identification Coding (SIDC) string conforms to MIL-STD-2525E / APP-6E length and character constraints.
 */
export function isValidSidc2525e(sidc: string): boolean {
  return SIDC_2525E_PATTERN.test(sidc);
}

/**
 * Produces a deterministic SVG placeholder badge or metadata descriptor for a 2525E unit symbol.
 */
export function describeSidc2525e(
  sidc: string,
  scaleTier: ScaleTierName = "Tactical"
): Sidc2525eDescriptor {
  if (!isValidSidc2525e(sidc)) {
    throw new Error(`Invalid MIL-STD-2525E SIDC format: ${sidc}`);
  }
  const idCode = sidc.charAt(3);
  const affiliation =
    idCode === "3"
      ? "FRIEND"
      : idCode === "6"
        ? "HOSTILE"
        : idCode === "4"
          ? "NEUTRAL"
          : "UNKNOWN";

  return {
    sidc,
    standard: "MIL_STD_2525E",
    affiliation,
    scaleTier,
  };
}
