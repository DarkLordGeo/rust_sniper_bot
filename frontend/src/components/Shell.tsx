import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { formatAge, formatInt } from "../services/format";
import type { FeedState } from "../hooks/useLiveFeed";
import { useNow } from "../hooks/useNow";
import type { Route } from "../hooks/useHashRoute";
import { Dot } from "./ui";

const NAV: { page: Route["page"]; label: string; icon: string }[] = [
  { page: "overview", label: "Overview", icon: "◫" },
  { page: "launches", label: "Live launches", icon: "⚡" },
  { page: "positions", label: "Positions", icon: "◧" },
  { page: "trades", label: "Trade history", icon: "⇅" },
  { page: "logs", label: "Logs", icon: "≡" },
  { page: "settings", label: "Settings", icon: "⚙" },
];

export function Shell({ route, feed, children }: { route: Route; feed: FeedState; children: ReactNode }) {
  const now = useNow();
  const { data: status } = useQuery({ queryKey: keys.status, queryFn: api.engineStatus, refetchInterval: feed === "open" ? false : 5000 });
  const active = route.page === "token" ? "launches" : route.page;

  return (
    <div className="flex h-full flex-col">
      <header className="flex h-11 shrink-0 items-center gap-4 border-b border-line bg-panel px-4">
        <a href="#/" className="flex items-center gap-2 font-semibold tracking-tight">
          <span className="text-accent">◎</span> Solana Sniper
        </a>
        <span className="rounded border border-down/40 bg-down/10 px-2 py-0.5 text-[10px] font-bold tracking-wider text-down" title="No real transactions are ever signed or sent">
          PAPER TRADING · ALL TRADES SIMULATED
        </span>
        {status && (
          <span className={`rounded px-2 py-0.5 text-[10px] font-bold uppercase ${status.mode === "live" ? "bg-up/10 text-up" : "bg-warn/10 text-warn"}`}>
            {status.mode} data
          </span>
        )}
        <div className="ml-auto flex items-center gap-5 text-[11px] text-muted">
          {status && (
            <>
              <span className="flex items-center gap-1.5"><Dot state={status.connection} /> {status.provider} · {status.connection}</span>
              <span className="num">slot {formatInt(status.last_slot)}</span>
              <span className="num">last event {status.last_event_at ? `${formatAge(status.last_event_at, now)} ago` : "—"}</span>
            </>
          )}
          <span className="flex items-center gap-1.5" title="Dashboard ⇄ backend WebSocket"><Dot state={feed} /> feed</span>
        </div>
      </header>
      {status?.mode === "demo" && (
        <div className="shrink-0 border-b border-warn/30 bg-warn/10 px-4 py-1 text-[11px] text-warn">
          DEMO MODE: synthetic Pump.fun events generated locally. Tokens, addresses and prices are not real market data.
        </div>
      )}
      <div className="flex min-h-0 flex-1">
        <nav className="w-48 shrink-0 border-r border-line bg-panel p-2">
          {NAV.map((n) => (
            <a key={n.page} href={`#/${n.page === "overview" ? "" : n.page}`}
              className={`mb-0.5 flex items-center gap-2 rounded px-2.5 py-1.5 text-[12px] ${active === n.page ? "bg-panel-2 text-text" : "text-muted hover:bg-panel-2 hover:text-text"}`}>
              <span className="w-4 text-center">{n.icon}</span>{n.label}
            </a>
          ))}
        </nav>
        <main className="min-w-0 flex-1 overflow-auto p-4">{children}</main>
      </div>
    </div>
  );
}
