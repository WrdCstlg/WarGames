import React, { useCallback, useEffect, useMemo, useState } from "react";
import { verifySymbologyInvariants } from "@polemos/symbology-msdl";
import "./console.css";
import {
  DEFAULT_GATEWAY_URL,
  SESSION_ROLES,
  fetchCatalog,
  fetchCop,
  fetchGeoPolygons,
  openPlwsWireProbe,
  postDeploy,
  postOrder,
  postScenario,
  postStep,
  roleFaction,
  type BasemapStyle,
  type CatalogResponseData,
  type CopResponseData,
  type LandPoly,
  type MapMode,
  type PlwsFrameSummary,
  type SessionRoleName,
} from "./wargameClient.js";
import { WorldMapViewport } from "./WorldMapViewport.js";
import { OrbatPanel } from "./OrbatPanel.js";
import { CommandHud } from "./CommandHud.js";

export function App(): React.JSX.Element {
  const symOk = useMemo(() => verifySymbologyInvariants(), []);
  const gw = DEFAULT_GATEWAY_URL;
  const [role, setRole] = useState<SessionRoleName>("BlueCommand");
  const [catalog, setCatalog] = useState<CatalogResponseData | null>(null);
  const [cop, setCop] = useState<CopResponseData | null>(null);
  const [landPolys, setLandPolys] = useState<readonly LandPoly[]>([]);
  const [plws, setPlws] = useState<PlwsFrameSummary | null>(null);
  const [selUnitId, setSelUnitId] = useState<number | null>(null);
  const [selTrkId, setSelTrkId] = useState<number | null>(null);
  const [sku, setSku] = useState("SKU-AIM120D");
  const [salvo, setSalvo] = useState(6);
  const [deployTpl, setDeployTpl] = useState("blue_af_f35");
  const [mode, setMode] = useState<MapMode>("SELECT");
  const [basemap, setBasemap] = useState<BasemapStyle>("DARK");
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [aiOpfor, setAiOpfor] = useState(true);
  const [toast, setToast] = useState("Conventional Joint Operations Ready. Select any unit or press PLAY.");
  const [auditMsg, setAuditMsg] = useState("");

  const refresh = useCallback(async () => {
    try {
      const next = await fetchCop(gw, role);
      setCop(next);
      const list = next.truth_units ?? next.own_units;
      setSelUnitId((p) => (list.some((u) => u.entity_id === p && u.hull_count > 0) ? p : list[0]?.entity_id ?? null));
      setSelTrkId((p) => (next.sensor_tracks.some((t) => t.track_id === p) ? p : next.sensor_tracks[0]?.track_id ?? p));
    } catch (e) {
      setToast(`Gateway warning: ${e instanceof Error ? e.message : "offline"}`);
    }
  }, [gw, role]);

  useEffect(() => {
    void fetchGeoPolygons().then(setLandPolys);
    void fetchCatalog(gw).then((cat) => {
      setCatalog(cat);
      const f = roleFaction(role);
      const t = cat.reserves.find((r) => f === 0 || r.faction_id === f);
      if (t) setDeployTpl(t.template_id);
    }).catch(() => {});
  }, [gw, role]);

  useEffect(() => { void refresh(); }, [refresh]);

  useEffect(() => (cop ? openPlwsWireProbe(gw, cop.run_id, role, setPlws) : undefined), [gw, cop?.run_id, cop?.tick_index, role]);

  const units = cop?.truth_units ?? cop?.own_units ?? [];
  const selUnit = units.find((u) => u.entity_id === selUnitId) ?? null;

  useEffect(() => { if (selUnit) setSku(selUnit.primary_sku); }, [selUnit?.entity_id]);

  useEffect(() => {
    if (!playing || role === "GreenNeutral") return;
    const id = globalThis.setInterval(() => {
      void postStep(gw, role, 30, speed, aiOpfor).then(refresh).catch(() => {});
    }, 1300);
    return () => globalThis.clearInterval(id);
  }, [playing, gw, role, speed, aiOpfor, refresh]);

  const sendOrd = (pfx: string, kind: string, payload: Record<string, unknown>) =>
    selUnit
      ? postOrder(gw, role, {
          order_id: `${pfx}-${Date.now()}`,
          issuer_id: `${role}-HQ`,
          faction_id: selUnit.faction_id,
          target_unit_ids: [selUnit.entity_id],
          issued_tick: cop?.tick_index ?? 0,
          c2_channel: selUnit.domain === "Subsurface" ? "AcousticSub" : "Satcom",
          payload_type: kind,
          payload: { kind, ...payload },
        })
      : Promise.resolve();

  const onMapAction = async (lat: number, lon: number): Promise<void> => {
    try {
      if (mode === "DEPLOY") {
        await postDeploy(gw, role, deployTpl, Number(lat.toFixed(4)), Number(lon.toFixed(4)));
        setMode("SELECT");
        setToast(`Deployed ${deployTpl} at ${lat.toFixed(2)}N, ${lon.toFixed(2)}E.`);
      } else if (selUnit) {
        await sendOrd("MOV", "MoveOrder", {
          waypoints: [{ lat_deg: Number(lat.toFixed(4)), lon_deg: Number(lon.toFixed(4)), alt_m: selUnit.alt_m }],
          speed_limit_mps: selUnit.max_speed_mps,
          domain: selUnit.domain,
        });
        setMode("SELECT");
        setToast(`${selUnit.callsign} moving to ${lat.toFixed(2)}N, ${lon.toFixed(2)}E.`);
      }
      await refresh();
    } catch (e) {
      setToast(e instanceof Error ? e.message : "Order failed");
    }
  };

  const onFire = async (): Promise<void> => {
    if (!selUnit || !selTrkId) return;
    const wpn = catalog?.weapons.find((w) => w.sku === sku);
    try {
      await sendOrd("ENG", "EngageOrder", {
        target_track_or_node_id: selTrkId,
        munition_sku_id: sku,
        salvo_count: salvo,
        max_range_m: wpn?.max_range_m ?? 180000,
      });
      setToast(`${selUnit.callsign} fired ${salvo}x ${sku} at Target #${selTrkId}!`);
      await refresh();
    } catch (e) {
      setToast(e instanceof Error ? e.message : "Strike failed");
    }
  };

  const onTestWmd = async (): Promise<void> => {
    if (!selUnit) return;
    try {
      await sendOrd("WMD", "EngageOrder", {
        target_track_or_node_id: 202,
        munition_sku_id: "SKU-B61-12-THERMONUCLEAR",
        salvo_count: 1,
        max_range_m: 150000,
      });
    } catch (e) {
      setAuditMsg(`RING 1A REJECTED: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const wpnRangeKm = (catalog?.weapons.find((w) => w.sku === sku)?.max_range_m ?? 0) / 1000;

  return (
    <div className="wg-app">
      <header className="wg-topbar">
        <div className="wg-brand">
          <strong>POLEMOS // JOINT CONVENTIONAL WARGAME</strong>
          <span className="wg-sub">{cop?.theater.name ?? "Connecting..."} | 2525E {symOk ? "OK" : "ERR"}</span>
        </div>
        <div className="wg-controls">
          <select aria-label="Theater" className="wg-select-sm" value={cop?.theater.id ?? "suwalki_baltic"} onChange={(e) => { setPlaying(false); void postScenario(gw, role === "GreenNeutral" ? "WhiteCellAdjudicator" : role, e.target.value).then(refresh); }}>
            {(catalog?.theaters ?? []).map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}
          </select>
          <select aria-label="Role" className="wg-select-sm" value={role} onChange={(e) => { setPlaying(false); setRole(e.target.value as SessionRoleName); }}>
            {SESSION_ROLES.map((r) => <option key={r} value={r}>{r}</option>)}
          </select>
          <button type="button" className={playing ? "wg-btn wg-btn-warn" : "wg-btn wg-btn-pri"} disabled={role === "GreenNeutral"} onClick={() => setPlaying((v) => !v)}>
            {playing ? "PAUSE" : "PLAY"}
          </button>
          <button type="button" className="wg-btn" disabled={role === "GreenNeutral"} onClick={() => void postStep(gw, role, 30, speed, aiOpfor).then(refresh)}>
            STEP +30s
          </button>
          <button type="button" className="wg-btn" onClick={() => setSpeed((s) => (s === 1 ? 3 : 1))}>{speed}x</button>
          <button type="button" className={aiOpfor ? "wg-btn wg-btn-pri" : "wg-btn"} onClick={() => setAiOpfor((v) => !v)}>
            AI OPFOR: {aiOpfor ? "ON" : "OFF"}
          </button>
          <span className="wg-clock">TICK {cop?.tick_index ?? 0}</span>
          <span className="wg-pill-ok">CONVENTIONAL ONLY // NO WMD</span>
        </div>
      </header>

      <div className="wg-toast">{toast}</div>

      <div className="wg-main">
        <OrbatPanel
          cop={cop}
          role={role}
          reserves={catalog?.reserves ?? []}
          selectedUnitId={selUnitId}
          selectedTrackId={selTrkId}
          deployTplId={deployTpl}
          mapMode={mode}
          onSelectUnit={(id) => { setSelUnitId(id); setMode("SELECT"); }}
          onSelectTrack={setSelTrkId}
          onDeployTplChange={setDeployTpl}
          onArmDeployMode={() => setMode((m) => (m === "DEPLOY" ? "SELECT" : "DEPLOY"))}
        />
        <WorldMapViewport
          cop={cop}
          landPolys={landPolys}
          selectedUnitId={selUnitId}
          selectedTrackId={selTrkId}
          weaponRangeKm={wpnRangeKm}
          mapMode={mode}
          basemap={basemap}
          onBasemapChange={setBasemap}
          onSelectUnit={setSelUnitId}
          onSelectTrack={setSelTrkId}
          onMapAction={(la, lo) => void onMapAction(la, lo)}
        />
        <CommandHud
          cop={cop}
          role={role}
          weapons={catalog?.weapons ?? []}
          selectedUnit={selUnit}
          selectedTrackId={selTrkId}
          selectedSku={sku}
          salvoCount={salvo}
          mapMode={mode}
          plws={plws}
          auditMsg={auditMsg}
          onSkuChange={setSku}
          onSalvoChange={setSalvo}
          onSelectTrack={setSelTrkId}
          onModeChange={setMode}
          onFireSalvo={() => void onFire()}
          onTestWmdGate={() => void onTestWmd()}
        />
      </div>
    </div>
  );
}
