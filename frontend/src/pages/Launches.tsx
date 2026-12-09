import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import type { Verdict } from "../types/api";
import { TokenTable } from "../components/TokenTable";
import { ErrorBox, Panel } from "../components/ui";

const FILTERS: { id: "all" | Verdict; label: string }[] = [
  { id: "all", label: "All" },
  { id: "eligible", label: "Passed" },
  { id: "insufficient_data", label: "No data" },
  { id: "reject", label: "Rejected" },
];

export function Launches() {
  const { data, error, isLoading } = useQuery({ queryKey: keys.tokens, queryFn: () => api.tokens() });
  const [filter, setFilter] = useState<"all" | Verdict>("all");
  const [q, setQ] = useState("");
  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return (data ?? []).filter((t) =>
      (filter === "all" || t.risk_verdict === filter) &&
      (!needle || t.symbol.toLowerCase().includes(needle) || t.name.toLowerCase().includes(needle) || t.mint.toLowerCase().startsWith(needle) || t.creator.toLowerCase().startsWith(needle)),
    );
  }, [data, filter, q]);

  return (
    <Panel
      title={`Live launches · ${rows.length}`}
      right={
        <div className="flex items-center gap-2">
          {FILTERS.map((f) => (
            <button key={f.id} type="button" onClick={() => setFilter(f.id)}
              className={`rounded px-2 py-0.5 text-[11px] ${filter === f.id ? "bg-accent/20 text-accent" : "text-muted hover:text-text"}`}>{f.label}</button>
          ))}
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search symbol, name, mint, creator"
            className="ml-2 h-6 w-64 rounded border border-line bg-bg px-2 text-[11px] outline-none focus:border-accent" />
        </div>
      }
    >
      {error ? <ErrorBox error={error} /> : isLoading ? <div className="p-4 text-muted">Loading…</div> : <TokenTable tokens={rows} />}
    </Panel>
  );
}
