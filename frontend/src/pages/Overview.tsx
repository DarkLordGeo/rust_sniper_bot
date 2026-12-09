import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { formatInt, formatSignedSol, formatSol, formatTime } from "../services/format";
import { TokenTable } from "../components/TokenTable";
import { Dot, ErrorBox, Panel, Stat } from "../components/ui";

export function Overview() {
  const stats = useQuery({ queryKey: keys.stats, queryFn: api.statistics, refetchInterval: 10_000 });
  const status = useQuery({ queryKey: keys.status, queryFn: api.engineStatus });
  const tokens = useQuery({ queryKey: keys.tokens, queryFn: () => api.tokens() });
  const events = useQuery({ queryKey: keys.events, queryFn: () => api.engineEvents() });
  const s = stats.data;
  const st = status.data;
  const pnlTone = (v: number | null | undefined) => (v == null || v === 0 ? undefined : v > 0 ? "up" : "down");
  const problems = (events.data ?? []).filter((e) => e.level === "warn" || e.level === "error").slice(0, 8);

  return (
    <div className="space-y-4">
      {stats.error && <ErrorBox error={stats.error} />}
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4 xl:grid-cols-6">
        <Stat label="Engine" value={<span className="flex items-center gap-2 text-base"><Dot state={st?.connection ?? "connecting"} />{st?.connection ?? "…"}</span>} sub={st ? `${st.mode} · ${st.provider}` : undefined} />
        <Stat label="Tokens detected" value={formatInt(s?.tokens.detected)} sub={`${formatInt(s?.tokens.last_hour)} in the last hour`} />
        <Stat label="Rejected" value={formatInt(s?.tokens.rejected)} tone="down" sub="critical fail or score over limit" />
        <Stat label="Insufficient data" value={formatInt(s?.tokens.insufficient_data)} tone="warn" sub="unknown ≠ safe" />
        <Stat label="Passed checks" value={formatInt(s?.tokens.eligible)} tone="up" sub="not a safety guarantee" />
        <Stat label="Active paper positions" value={formatInt(s?.paper.active_positions)} sub="strategy: Phase 4" />
      </div>
      <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Stat label="Simulated balance (SOL)" value={formatSol(s?.paper.balance_sol)} sub={`start ${formatSol(s?.paper.starting_balance_sol, 1)} SOL · simulated`} />
        <Stat label="Realized P&L (SOL)" value={formatSignedSol(s?.paper.realized_pnl_sol)} tone={pnlTone(s?.paper.realized_pnl_sol)} sub="simulated" />
        <Stat label="Unrealized P&L (SOL)" value={formatSignedSol(s?.paper.unrealized_pnl_sol)} tone={pnlTone(s?.paper.unrealized_pnl_sol)} sub="simulated" />
        <Stat label="Paper trades" value={formatInt(s?.paper.trades_total)} sub={`${formatInt(s?.paper.trades_failed)} failed · fees ${formatSol(s?.paper.fees_paid_sol)} SOL`} />
      </div>
      <div className="grid gap-4 xl:grid-cols-3">
        <Panel title="Latest launches" right={<a href="#/launches" className="text-[11px] text-accent">view all →</a>} className="xl:col-span-2">
          <TokenTable tokens={(tokens.data ?? []).slice(0, 12)} compact />
        </Panel>
        <div className="space-y-4">
          <Panel title="Ingestion counters">
            <dl className="grid grid-cols-2 gap-x-4 gap-y-1.5 p-3 text-[12px]">
              {st && Object.entries(st.counters).map(([k, v]) => (
                <div key={k} className="flex justify-between gap-2"><dt className="text-muted">{k.replaceAll("_", " ")}</dt><dd className={`num ${v > 0 && /error|reconnect/.test(k) ? "text-warn" : ""}`}>{formatInt(v)}</dd></div>
              ))}
            </dl>
          </Panel>
          <Panel title="Recent warnings" right={<a href="#/logs" className="text-[11px] text-accent">logs →</a>}>
            {problems.length === 0 ? <div className="p-3 text-[12px] text-muted">No warnings.</div> : (
              <ul className="divide-y divide-line/60 text-[12px]">
                {problems.map((e) => (
                  <li key={e.id} className="flex gap-2 px-3 py-1.5"><span className="num text-muted">{formatTime(e.created_at)}</span><span className={e.level === "error" ? "text-down" : "text-warn"}>{e.message}</span></li>
                ))}
              </ul>
            )}
          </Panel>
        </div>
      </div>
    </div>
  );
}
