import React, { useEffect, useRef, useState } from "react";
import {
  DEFAULT_RUN_ID,
  ROLE_POLICIES,
  resolveGatewayEndpoints,
  type SessionRoleName,
} from "./GatewayClient.js";
import { buildOrderTemplate, validateCbmlOrderJson } from "./cbmlValidation.js";
import type { TacticalTrackEntry } from "./tacticalRoster.js";

export interface OrderConsoleProps {
  readonly role: SessionRoleName;
  readonly gatewayUrl: string;
  readonly selectedTrack: TacticalTrackEntry;
  readonly resetSignal: number;
  readonly onDraftChange: (rawJson: string) => void;
  readonly onOrderAdjudicated: () => void;
}

export function OrderConsole(props: OrderConsoleProps): React.JSX.Element {
  const { role, gatewayUrl, selectedTrack, resetSignal, onDraftChange, onOrderAdjudicated } = props;
  const [seq, setSeq] = useState<number>(1);
  const [text, setText] = useState<string>(() =>
    JSON.stringify(buildOrderTemplate("MoveOrder", role, selectedTrack, 1), null, 2)
  );
  const [msg, setMsg] = useState<string>("Ready for C-BML validation and gateway adjudication.");
  const abortRef = useRef<AbortController | null>(null);

  const sync = (next: string): void => {
    setText(next);
    onDraftChange(next);
  };

  useEffect(() => {
    const next = JSON.stringify(buildOrderTemplate("MoveOrder", role, selectedTrack, 1), null, 2);
    setText(next);
    onDraftChange(next);
    setMsg("Synced to selected track and RBAC role.");
  }, [role, selectedTrack, resetSignal, onDraftChange]);

  useEffect(() => () => abortRef.current?.abort(), []);

  const errs = validateCbmlOrderJson(text);
  const pol = ROLE_POLICIES[role];

  const load = (k: "MoveOrder" | "EngageOrder"): void =>
    sync(JSON.stringify(buildOrderTemplate(k, role, selectedTrack, seq), null, 2));

  const send = (body: string, stepSeq: boolean): void => {
    const ep = resolveGatewayEndpoints(gatewayUrl, DEFAULT_RUN_ID, role);
    if (!ep) {
      setMsg("Invalid gateway URL.");
      return;
    }
    abortRef.current?.abort();
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    const t = globalThis.setTimeout(() => ctrl.abort(), 3500);
    setMsg(`POST ${ep.orders}...`);
    void fetch(ep.orders, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body,
      signal: ctrl.signal,
    })
      .then(async (res) => {
        globalThis.clearTimeout(t);
        const raw = await res.text();
        if (res.ok) {
          const j = JSON.parse(raw) as {
            code?: string;
            data?: { tick_index?: number; engagements_recorded?: number; state_sha256_hex?: string };
          };
          const d = j.data;
          setMsg(
            `HTTP 200 ${j.code ?? "OK"} | Tick #${d?.tick_index ?? 0} | Salvo Hits: ${d?.engagements_recorded ?? 0} | SHA: ${(d?.state_sha256_hex ?? "").slice(0, 12)}...`
          );
          if (stepSeq) {
            setSeq((n) => n + 1);
            onOrderAdjudicated();
          }
        } else {
          setMsg(`HTTP ${res.status}: ${raw.slice(0, 110)}`);
        }
      })
      .catch(() => {
        globalThis.clearTimeout(t);
        setMsg("Gateway offline; draft preserved.");
      });
  };

  return (
    <section className="c4-card" aria-labelledby="ord-h">
      <div className="c4-split">
        <h2 id="ord-h" className="c4-h2">C-BML Order Adjudicator &amp; Validator</h2>
        <span className={errs.length === 0 ? "c4-badge c4-badge-ok" : "c4-badge c4-badge-err"}>
          {errs.length === 0 ? "SCHEMA VALID" : `${errs.length} ISSUE(S)`}
        </span>
      </div>

      <div className="c4-row-center">
        <button type="button" className="c4-btn" onClick={() => load("MoveOrder")}>MoveOrder</button>
        <button type="button" className="c4-btn" onClick={() => load("EngageOrder")}>EngageOrder (Salvo)</button>
        <button type="button" className="c4-btn" onClick={() => send('{"tamper":1}', false)}>
          Probe 422/403 Gate
        </button>
      </div>

      <div className="c4-field">
        <label className="c4-label" htmlFor="cbml-txt">C-BML OrderEnvelope JSON (Ring 1A Gate)</label>
        <textarea
          id="cbml-txt"
          className="c4-textarea"
          value={text}
          onChange={(e) => sync(e.target.value)}
          aria-invalid={errs.length > 0}
        />
      </div>

      {errs.length > 0 && (
        <ul className="c4-banner c4-banner-warn">
          {errs.map((er) => <li key={er}>{er}</li>)}
        </ul>
      )}
      {!pol.canOrder && (
        <div className="c4-banner c4-banner-warn">Observer ({role}): read-only RBAC (HTTP 403).</div>
      )}

      <div className="c4-row-center">
        <button type="button" className="c4-btn c4-btn-primary" disabled={errs.length > 0 || !pol.canOrder} onClick={() => send(text, true)}>
          Transmit Order
        </button>
        <span className="c4-sub" role="status">{msg}</span>
      </div>
    </section>
  );
}
