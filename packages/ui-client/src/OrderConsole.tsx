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
}

export function OrderConsole(props: OrderConsoleProps): React.JSX.Element {
  const { role, gatewayUrl, selectedTrack, resetSignal } = props;
  const [orderText, setOrderText] = useState<string>(() =>
    JSON.stringify(buildOrderTemplate("MoveOrder", role, selectedTrack), null, 2)
  );
  const [dispatchStatus, setDispatchStatus] = useState<string>(
    "Ready for C-BML validation or gateway dispatch."
  );
  const abortRef = useRef<AbortController | null>(null);

  useEffect(() => {
    setOrderText(JSON.stringify(buildOrderTemplate("MoveOrder", role, selectedTrack), null, 2));
    setDispatchStatus("Draft synced to selected track and role.");
  }, [role, selectedTrack, resetSignal]);

  useEffect(() => () => abortRef.current?.abort(), []);

  const errors = validateCbmlOrderJson(orderText);
  const policy = ROLE_POLICIES[role];

  const loadKind = (kind: "MoveOrder" | "EngageOrder"): void => {
    setOrderText(JSON.stringify(buildOrderTemplate(kind, role, selectedTrack), null, 2));
  };

  const handleDispatch = (): void => {
    const endpoints = resolveGatewayEndpoints(gatewayUrl, DEFAULT_RUN_ID, role);
    if (!endpoints) {
      setDispatchStatus("Invalid gateway URL; draft preserved locally.");
      return;
    }
    abortRef.current?.abort();
    const ctrl = new AbortController();
    abortRef.current = ctrl;
    const timer = globalThis.setTimeout(() => ctrl.abort(), 3500);
    setDispatchStatus(`POST ${endpoints.ordersUrl}...`);
    void fetch(endpoints.ordersUrl, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: orderText,
      signal: ctrl.signal,
    })
      .then(async (res) => {
        globalThis.clearTimeout(timer);
        const body = await res.text();
        setDispatchStatus(`HTTP ${res.status}: ${body.slice(0, 120) || res.statusText}`);
      })
      .catch(() => {
        globalThis.clearTimeout(timer);
        setDispatchStatus("Gateway offline; validated C-BML draft preserved locally.");
      });
  };

  return (
    <section className="c4-card" aria-labelledby="order-console-heading">
      <div className="c4-split">
        <h2 id="order-console-heading" className="c4-h2">
          C-BML Order Preview &amp; Validator
        </h2>
        <span className={errors.length === 0 ? "c4-badge c4-badge-ok" : "c4-badge c4-badge-err"}>
          {errors.length === 0 ? "SCHEMA VALID" : `${errors.length} ISSUE(S)`}
        </span>
      </div>

      <div className="c4-row-center">
        <button type="button" className="c4-btn" onClick={() => loadKind("MoveOrder")}>
          MoveOrder Template
        </button>
        <button type="button" className="c4-btn" onClick={() => loadKind("EngageOrder")}>
          EngageOrder Template
        </button>
        <button type="button" className="c4-btn" onClick={() => loadKind("MoveOrder")}>
          Reset Draft (Esc)
        </button>
      </div>

      <div className="c4-field" style={{ marginTop: "0.5rem" }}>
        <label className="c4-label" htmlFor="cbml-order-textarea">
          C-BML OrderEnvelope JSON (Draft 2020-12 Grammar)
        </label>
        <textarea
          id="cbml-order-textarea"
          className="c4-textarea"
          value={orderText}
          onChange={(e) => setOrderText(e.target.value)}
          aria-invalid={errors.length > 0}
        />
      </div>

      {errors.length > 0 && (
        <ul className="c4-banner c4-banner-warn">
          {errors.map((err) => (
            <li key={err}>{err}</li>
          ))}
        </ul>
      )}
      {!policy.canIssueOrders && (
        <div className="c4-banner c4-banner-warn">
          Observer Role ({role}): preview active; live order transmit blocked by RBAC.
        </div>
      )}

      <div className="c4-row-center">
        <button
          type="button"
          className="c4-btn c4-btn-primary"
          disabled={errors.length > 0 || !policy.canIssueOrders}
          onClick={handleDispatch}
        >
          Transmit Order
        </button>
        <span className="c4-sub" role="status" aria-live="polite">
          {dispatchStatus}
        </span>
      </div>
    </section>
  );
}
