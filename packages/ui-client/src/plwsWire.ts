import type { PerceptualFilterModeName } from "@polemos/schemas";

export interface PlwsFrameSummary {
  readonly byteLength: number;
  readonly magic: string;
  readonly magicValid: boolean;
  readonly tickIndex: number;
  readonly wireFilterMode: PerceptualFilterModeName;
  readonly viewerFactionId: number;
  readonly perceptualTrackCount: number;
  readonly fowWireCompliant: boolean;
}

export function inspectPlwsFrame(
  buffer: ArrayBuffer,
  isWhiteCellRole: boolean,
  fallbackFactionId: number
): PlwsFrameSummary {
  const bytes = new Uint8Array(buffer);
  const dv = new DataView(buffer);
  const magic =
    bytes.byteLength >= 8
      ? String.fromCharCode(bytes[4] ?? 0, bytes[5] ?? 0, bytes[6] ?? 0, bytes[7] ?? 0)
      : "SHORT";
  const magicValid = magic === "PLWS";
  let tickIndex = 0;
  let wireFilterMode: PerceptualFilterModeName = "FactionSensorFiltered";
  let viewerFactionId = fallbackFactionId;
  let perceptualTrackCount = 0;
  let truthSlotPresent = false;

  if (magicValid && buffer.byteLength >= 12) {
    const rootPos = dv.getUint32(0, true);
    if (rootPos >= 4 && rootPos + 4 <= buffer.byteLength) {
      const vtablePos = rootPos - dv.getInt32(rootPos, true);
      if (vtablePos >= 0 && vtablePos + 4 <= buffer.byteLength) {
        const vtableLen = dv.getUint16(vtablePos, true);
        const slot = (off: number): number =>
          off < vtableLen && vtablePos + off + 2 <= buffer.byteLength
            ? dv.getUint16(vtablePos + off, true)
            : 0;
        const tickOff = slot(6);
        if (tickOff > 0 && rootPos + tickOff + 8 <= buffer.byteLength) {
          tickIndex = Number(dv.getBigUint64(rootPos + tickOff, true));
        }
        const filterOff = slot(12);
        const rawFilter =
          filterOff > 0 && rootPos + filterOff + 1 <= buffer.byteLength
            ? dv.getUint8(rootPos + filterOff)
            : 0;
        wireFilterMode = rawFilter === 0 ? "WhiteCellGroundTruth" : "FactionSensorFiltered";
        const facOff = slot(14);
        viewerFactionId =
          facOff > 0 && rootPos + facOff + 2 <= buffer.byteLength
            ? dv.getUint16(rootPos + facOff, true)
            : 0;
        truthSlotPresent = slot(18) !== 0;
        const trkOff = slot(20);
        if (trkOff > 0 && rootPos + trkOff + 4 <= buffer.byteLength) {
          const vecPos = rootPos + trkOff + dv.getUint32(rootPos + trkOff, true);
          if (vecPos + 4 <= buffer.byteLength) perceptualTrackCount = dv.getUint32(vecPos, true);
        }
      }
    }
  }

  const fowWireCompliant =
    isWhiteCellRole || (!truthSlotPresent && wireFilterMode === "FactionSensorFiltered");

  return {
    byteLength: buffer.byteLength,
    magic,
    magicValid,
    tickIndex,
    wireFilterMode,
    viewerFactionId,
    perceptualTrackCount,
    fowWireCompliant,
  };
}

export function resolveGatewayEndpoints(
  rawBaseUrl: string,
  runId: string,
  roleQueryValue: string
): { readonly healthUrl: string; readonly wsUrl: string; readonly ordersUrl: string } | null {
  try {
    const parsed = new URL(rawBaseUrl.trim());
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return null;
    const base = `${parsed.protocol}//${parsed.host}`;
    const wsProto = parsed.protocol === "https:" ? "wss:" : "ws:";
    const roleParam = encodeURIComponent(roleQueryValue);
    return {
      healthUrl: `${base}/healthz`,
      wsUrl: `${wsProto}//${parsed.host}/ws/sim/${encodeURIComponent(runId)}?role=${roleParam}`,
      ordersUrl: `${base}/api/v1/orders?role=${roleParam}`,
    };
  } catch {
    return null;
  }
}
