import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { formatTime } from "../services/format";
import { Empty, ErrorBox, Panel, td, th } from "../components/ui";

const LEVELS = ["all", "info", "warn", "error"] as const;
const rank = { debug: 0, info: 1, warn: 2, error: 3 } as const;

export function Logs() {
  const { data, error } = useQuery({ queryKey: keys.events, queryFn: () => api.engineEvents() });
  const [level, setLevel] = useState<(typeof LEVELS)[number]>("all");
  const rows = (data ?? []).filter((e) => level === "all" || rank[e.level] >= rank[level]);
  return (
    <Panel title={`Engine log · ${rows.length}`} right={
      <div className="flex gap-1">{LEVELS.map((l) => (
        <button key={l} type="button" onClick={() => setLevel(l)} className={`rounded px-2 py-0.5 text-[11px] ${level === l ? "bg-accent/20 text-accent" : "text-muted hover:text-text"}`}>{l}</button>
      ))}</div>
    }>
      {error ? <ErrorBox error={error} /> : rows.length === 0 ? <Empty>No log entries.</Empty> : (
        <table className="w-full text-[12px]">
          <thead className="border-b border-line"><tr><th className={th}>Time</th><th className={th}>Level</th><th className={th}>Kind</th><th className={th}>Message</th><th className={th}>Details</th></tr></thead>
          <tbody>
            {rows.map((e) => (
              <tr key={e.id} className="border-b border-line/60 align-top">
                <td className={`${td} num text-muted`}>{formatTime(e.created_at)}</td>
                <td className={`${td} font-semibold uppercase ${e.level === "error" ? "text-down" : e.level === "warn" ? "text-warn" : "text-muted"}`}>{e.level}</td>
                <td className={td}>{e.kind}</td>
                <td className="px-3 py-1.5">{e.message}</td>
                <td className="num max-w-md truncate px-3 py-1.5 text-[11px] text-muted" title={JSON.stringify(e.details)}>{JSON.stringify(e.details)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Panel>
  );
}
