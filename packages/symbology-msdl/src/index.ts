import type { GeoCoordWgs84Dto, ScaleTierName } from "@polemos/schemas";

export type SymbologyStandard = "MIL_STD_2525E" | "STANAG_APP_6E";
export type SidcAffiliation = "FRIEND" | "HOSTILE" | "NEUTRAL" | "UNKNOWN";
export type SidcDomain = "Land" | "Air" | "SeaSurface" | "Subsurface" | "Space";
export type SidcFrameShape =
  | "RECTANGLE"
  | "DIAMOND"
  | "SQUARE"
  | "QUATREFOIL"
  | "CIRCLE"
  | "UPPER_ARCH"
  | "LOWER_U";

export interface Sidc2525eDescriptor {
  readonly sidc: string;
  readonly standard: SymbologyStandard;
  readonly affiliation: SidcAffiliation;
  readonly scaleTier: ScaleTierName;
  readonly domain: SidcDomain;
  readonly echelonCode: string;
  readonly echelon: string;
  readonly echelonPip: string;
  readonly frameShape: SidcFrameShape;
  readonly fillColorHex: string;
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
const VALID_SCALES: readonly ScaleTierName[] = ["Tactical", "Operational", "Strategic"];

const ECHELON_TABLE: Readonly<Record<string, { readonly label: string; readonly pip: string }>> = {
  "11": { label: "TEAM", pip: "O" },
  "12": { label: "SQUAD", pip: "." },
  "13": { label: "SECTION", pip: ".." },
  "14": { label: "PLATOON", pip: "..." },
  "15": { label: "COMPANY", pip: "I" },
  "16": { label: "BATTALION", pip: "II" },
  "17": { label: "REGIMENT", pip: "III" },
  "18": { label: "BRIGADE", pip: "X" },
  "21": { label: "DIVISION", pip: "XX" },
  "22": { label: "CORPS", pip: "XXX" },
  "23": { label: "ARMY", pip: "XXXX" },
  "24": { label: "ARMY_GROUP", pip: "XXXXX" },
  "25": { label: "THEATER", pip: "XXXXXX" },
};

const NATO_FILL_COLORS: Readonly<Record<SidcAffiliation, string>> = {
  FRIEND: "#80E0FF",
  HOSTILE: "#FF8080",
  NEUTRAL: "#AAFFAA",
  UNKNOWN: "#FFFF80",
};

function decodeDomain(symbolSet: string): SidcDomain {
  if (symbolSet === "01" || symbolSet === "02" || symbolSet === "51") return "Air";
  if (symbolSet === "05" || symbolSet === "06") return "Space";
  if (symbolSet === "30" || symbolSet === "31") return "SeaSurface";
  if (symbolSet === "35" || symbolSet === "36" || symbolSet === "39") return "Subsurface";
  return "Land";
}

function decodeFrameShape(affiliation: SidcAffiliation, domain: SidcDomain): SidcFrameShape {
  if (domain === "Air" || domain === "Space") return "UPPER_ARCH";
  if (domain === "Subsurface") return "LOWER_U";
  if (domain === "SeaSurface" && affiliation === "FRIEND") return "CIRCLE";
  if (affiliation === "FRIEND") return "RECTANGLE";
  if (affiliation === "HOSTILE") return "DIAMOND";
  if (affiliation === "NEUTRAL") return "SQUARE";
  return "QUATREFOIL";
}

export function isValidSidc2525e(sidc: string): boolean {
  return typeof sidc === "string" && SIDC_2525E_PATTERN.test(sidc);
}

export function describeSidc2525e(
  sidc: string,
  scaleTier: ScaleTierName = "Tactical"
): Sidc2525eDescriptor {
  if (!isValidSidc2525e(sidc)) throw new Error(`Bad SIDC: ${sidc}`);
  if (!VALID_SCALES.includes(scaleTier)) throw new Error(`Bad tier: ${String(scaleTier)}`);
  const idCode = sidc.charAt(3);
  const affiliation: SidcAffiliation =
    idCode === "3" || idCode === "2"
      ? "FRIEND"
      : idCode === "6" || idCode === "5"
        ? "HOSTILE"
        : idCode === "4"
          ? "NEUTRAL"
          : "UNKNOWN";

  const domain = decodeDomain(sidc.slice(4, 6));
  const echelonCode = sidc.slice(8, 10);
  const echelonEntry = ECHELON_TABLE[echelonCode] ?? { label: "UNSPECIFIED", pip: "" };
  const frameShape = decodeFrameShape(affiliation, domain);

  return {
    sidc,
    standard: "MIL_STD_2525E",
    affiliation,
    scaleTier,
    domain,
    echelonCode,
    echelon: echelonEntry.label,
    echelonPip: echelonEntry.pip,
    frameShape,
    fillColorHex: NATO_FILL_COLORS[affiliation],
  };
}

function renderFrameGeometry(shape: SidcFrameShape, fill: string): string {
  const attrs = `fill="${fill}" stroke="#0b1017" stroke-width="2.2" stroke-linejoin="round"`;
  switch (shape) {
    case "RECTANGLE":
      return `<rect x="12" y="19" width="40" height="26" rx="1.5" ${attrs}/>`;
    case "SQUARE":
      return `<rect x="17" y="18" width="30" height="28" ${attrs}/>`;
    case "DIAMOND":
      return `<polygon points="32,15 50,32 32,49 14,32" ${attrs}/>`;
    case "CIRCLE":
      return `<circle cx="32" cy="32" r="15" ${attrs}/>`;
    case "UPPER_ARCH":
      return `<path d="M16,45 L16,29 A16,15 0 0,1 48,29 L48,45 Z" ${attrs}/>`;
    case "LOWER_U":
      return `<path d="M16,19 L16,35 A16,14 0 0,0 48,35 L48,19 Z" ${attrs}/>`;
    case "QUATREFOIL":
      return `<path d="M25,22 A7,7 0 0,1 39,22 A7,7 0 0,1 39,42 A7,7 0 0,1 25,42 A7,7 0 0,1 25,22 Z" ${attrs}/>`;
  }
}

function renderDomainGlyph(domain: SidcDomain, prefix: string): string {
  const s = 'fill="none" stroke="#0b1017" stroke-width="2.1" stroke-linecap="round"';
  if (domain === "Air") {
    if (prefix === "1104") return `<ellipse cx="32" cy="30" rx="10" ry="3.5" ${s}/><path d="M26,38 L32,33 L38,38" ${s}/>`;
    return `<path d="M21,36 L32,25 L43,36 M27,39 L37,39" ${s}/>`;
  }
  if (domain === "Space") {
    return `<polygon points="32,23 39,38 32,34 25,38" fill="#0b1017"/><circle cx="32" cy="21" r="1.8" fill="#0b1017"/>`;
  }
  if (domain === "SeaSurface") {
    return `<path d="M21,34 L43,34 L39,39 L25,39 Z M32,24 L32,34 M27,28 L37,28" ${s}/>`;
  }
  if (domain === "Subsurface") {
    return `<ellipse cx="32" cy="32" rx="10" ry="4" ${s}/><path d="M32,24 L32,28 M29,24 L34,24" ${s}/>`;
  }
  if (prefix === "1211") return `<rect x="21" y="27" width="22" height="10" rx="5" ${s}/>`;
  if (prefix === "1210") return `<path d="M16,22 L48,42 M48,22 L16,42" ${s}/><rect x="22" y="27" width="20" height="10" rx="5" ${s}/>`;
  if (prefix === "1301") return `<circle cx="32" cy="32" r="4.3" fill="#0b1017"/><path d="M24,25 L32,21 L40,25" ${s}/>`;
  if (prefix === "1401") return `<path d="M17,41 A15,12 0 0,1 47,41 M32,39 L32,24 M28,28 L32,23 L36,28" ${s}/>`;
  if (prefix === "1601") return `<path d="M14,36 L50,36" ${s}/><circle cx="25" cy="31" r="2.2" fill="#0b1017"/><circle cx="39" cy="31" r="2.2" fill="#0b1017"/>`;
  return `<path d="M16,22 L48,42 M48,22 L16,42" ${s}/>`;
}

export function renderSidc2525eSvg(sidc: string, scaleTier: ScaleTierName = "Tactical"): string {
  const d = describeSidc2525e(sidc, scaleTier);
  const tag = scaleTier === "Tactical" ? "TAC" : scaleTier === "Operational" ? "OPR" : "STR";
  const txt = 'text-anchor="middle" font-family="monospace" font-weight="700"';
  const pip = d.echelonPip ? `<text x="32" y="12" ${txt} font-size="9" fill="#dce6f2">${d.echelonPip}</text>` : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="${d.affiliation} ${d.domain} ${d.echelon}"><rect x="1" y="1" width="62" height="62" rx="6" fill="#101823" stroke="#26384d"/>${pip}${renderFrameGeometry(d.frameShape, d.fillColorHex)}${renderDomainGlyph(d.domain, sidc.slice(10, 14))}<text x="32" y="59" ${txt} font-size="8" fill="#93adc8">${tag}</text></svg>`;
}

export function verifySymbologyInvariants(): boolean {
  if (isValidSidc2525e("") || isValidSidc2525e("100310") || isValidSidc2525e("1003100016121100000!")) {
    throw new Error("bad SIDC accepted");
  }
  const bn = describeSidc2525e("10031000161211000000", "Operational");
  if (bn.affiliation !== "FRIEND" || bn.domain !== "Land" || bn.echelon !== "BATTALION" || bn.frameShape !== "RECTANGLE" || bn.fillColorHex !== "#80E0FF") {
    throw new Error("Friend Bn mismatch");
  }
  const air = describeSidc2525e("10060100151101000000", "Tactical");
  if (air.affiliation !== "HOSTILE" || air.domain !== "Air" || air.frameShape !== "UPPER_ARCH") {
    throw new Error("Hostile Air mismatch");
  }
  const svgA = renderSidc2525eSvg("10031000161211000000", "Tactical");
  const svgB = renderSidc2525eSvg("10031000161211000000", "Tactical");
  const svgS = renderSidc2525eSvg("10031000161211000000", "Strategic");
  if (svgA !== svgB || !svgA.startsWith("<svg") || !svgA.includes("#80E0FF") || svgA === svgS) {
    throw new Error("SVG determinism mismatch");
  }
  return true;
}
