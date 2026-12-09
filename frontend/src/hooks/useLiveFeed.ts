import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { keys } from "../services/api";
import type { EngineEvent, Token, WsMessage } from "../types/api";

export type FeedState = "connecting" | "open" | "closed";

/** Dashboard WebSocket: pushes server events into the React Query cache and
 *  reconnects with exponential backoff (refetching everything on reconnect). */
export function useLiveFeed(): FeedState {
  const qc = useQueryClient();
  const [state, setState] = useState<FeedState>("connecting");

  useEffect(() => {
    let ws: WebSocket | null = null;
    let retry = 0;
    let timer: number | undefined;
    let disposed = false;

    const handle = (msg: WsMessage) => {
      switch (msg.type) {
        case "engine_status":
          qc.setQueryData(keys.status, msg.data);
          break;
        case "token_detected":
          qc.setQueryData<Token[]>(keys.tokens, (old) =>
            old ? [msg.data, ...old.filter((t) => t.mint !== msg.data.mint)].slice(0, 500) : old,
          );
          void qc.invalidateQueries({ queryKey: keys.stats });
          break;
        case "risk_updated": {
          const r = msg.data;
          qc.setQueryData<Token[]>(keys.tokens, (old) =>
            old?.map((t) => (t.mint === r.mint ? { ...t, risk_score: r.score, risk_verdict: r.verdict, risk_confidence: r.confidence } : t)),
          );
          void qc.invalidateQueries({ queryKey: keys.token(r.mint) });
          break;
        }
        case "engine_log":
          qc.setQueryData<EngineEvent[]>(keys.events, (old) => (old ? [msg.data, ...old].slice(0, 500) : old));
          break;
        case "position_updated":
          void qc.invalidateQueries({ queryKey: keys.positions });
          void qc.invalidateQueries({ queryKey: keys.stats });
          break;
        case "trade_executed":
          void qc.invalidateQueries({ queryKey: keys.trades });
          break;
        case "resync":
          void qc.invalidateQueries();
          break;
      }
    };

    const connect = () => {
      setState("connecting");
      const proto = location.protocol === "https:" ? "wss" : "ws";
      ws = new WebSocket(`${proto}://${location.host}/ws`);
      ws.onopen = () => {
        if (retry > 0) void qc.invalidateQueries(); // fill the gap while we were away
        retry = 0;
        setState("open");
      };
      ws.onmessage = (e: MessageEvent<string>) => {
        try {
          handle(JSON.parse(e.data) as WsMessage);
        } catch (err) {
          console.error("bad ws message", err);
        }
      };
      ws.onerror = () => ws?.close();
      ws.onclose = () => {
        if (disposed) return;
        setState("closed");
        const delay = Math.min(15_000, 500 * 2 ** retry++);
        timer = window.setTimeout(connect, delay);
      };
    };

    connect();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
      ws?.close();
    };
  }, [qc]);

  return state;
}
