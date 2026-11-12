import type { PerceptualFilterModeName } from "@polemos/schemas";

export interface PlwsFrameSummary {
  readonly bytes: number;
  readonly magic: string;
  readonly valid: boolean;
  readonly tick: number;
  readonly mode: PerceptualFilterModeName;
  readonly faction: number;
  readonly tracks: number;
  readonly truth: number | null;
  readonly sl13Ok: boolean;
}

export function inspectPlwsFrame(
  buf: ArrayBuffer,
  whiteCell: boolean,
  fallbackFaction: number
): PlwsFrameSummary {
  const u8 = new Uint8Array(buf);
  const dv = new DataView(buf);
  const magic =
    u8.byteLength >= 8 ? String.fromCharCode(u8[4] ?? 0, u8[5] ?? 0, u8[6] ?? 0, u8[7] ?? 0) : "SHORT";
  const valid = magic === "PLWS";
  let tick = 0;
  let mode: PerceptualFilterModeName = "FactionSensorFiltered";
  let faction = fallbackFaction;
  let tracks = 0;
  let truth: number | null = null;
  let hasTruth = false;

  if (valid && buf.byteLength >= 12) {
    const root = dv.getUint32(0, true);
    if (root >= 4 && root + 4 <= buf.byteLength) {
      const vt = root - dv.getInt32(root, true);
      if (vt >= 0 && vt + 4 <= buf.byteLength) {
        const vtLen = dv.getUint16(vt, true);
        const slot = (o: number): number =>
          o < vtLen && vt + o + 2 <= buf.byteLength ? dv.getUint16(vt + o, true) : 0;
        const vecLen = (o: number): number => {
          if (o <= 0 || root + o + 4 > buf.byteLength) return 0;
          const vp = root + o + dv.getUint32(root + o, true);
          return vp + 4 <= buf.byteLength ? dv.getUint32(vp, true) : 0;
        };
        const tOff = slot(6);
        if (tOff > 0 && root + tOff + 8 <= buf.byteLength) {
          tick = Number(dv.getBigUint64(root + tOff, true));
        }
        const fOff = slot(12);
        const rawF = fOff > 0 && root + fOff + 1 <= buf.byteLength ? dv.getUint8(root + fOff) : 0;
        mode = rawF === 0 ? "WhiteCellGroundTruth" : "FactionSensorFiltered";
        const facOff = slot(14);
        if (facOff > 0 && root + facOff + 2 <= buf.byteLength) {
          faction = dv.getUint16(root + facOff, true);
        }
        const trOff = slot(18);
        hasTruth = trOff !== 0;
        if (hasTruth) truth = vecLen(trOff);
        tracks = vecLen(slot(20));
      }
    }
  }

  return {
    bytes: buf.byteLength,
    magic,
    valid,
    tick,
    mode,
    faction,
    tracks,
    truth,
    sl13Ok: whiteCell || (!hasTruth && mode === "FactionSensorFiltered"),
  };
}

export interface GatewayEndpoints {
  readonly health: string;
  readonly status: string;
  readonly ws: string;
  readonly orders: string;
}

export function resolveGatewayEndpoints(
  rawUrl: string,
  runId: string,
  role: string
): GatewayEndpoints | null {
  try {
    const u = new URL(rawUrl.trim());
    if (u.protocol !== "http:" && u.protocol !== "https:") return null;
    const base = `${u.protocol}//${u.host}`;
    const wsP = u.protocol === "https:" ? "wss:" : "ws:";
    const q = encodeURIComponent(role);
    return {
      health: `${base}/healthz`,
      status: `${base}/api/v1/status?role=${q}`,
      ws: `${wsP}//${u.host}/ws/sim/${encodeURIComponent(runId)}?role=${q}`,
      orders: `${base}/api/v1/orders?role=${q}`,
    };
  } catch {
    return null;
  }
}
