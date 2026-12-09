import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { ErrorBox, Panel } from "../components/ui";

function Entries({ obj }: { obj: Record<string, unknown> }) {
  return (
    <dl className="divide-y divide-line/60 text-[12px]">
      {Object.entries(obj).map(([k, v]) => (
        <div key={k} className="flex justify-between gap-4 px-3 py-1.5">
          <dt className="text-muted">{k.replaceAll("_", " ")}</dt>
          <dd className="num text-right">{v == null ? <span className="text-muted">—</span> : typeof v === "object" ? JSON.stringify(v) : String(v)}</dd>
        </div>
      ))}
    </dl>
  );
}

const asObj = (v: unknown) => (v && typeof v === "object" ? (v as Record<string, unknown>) : {});

export function Settings() {
  const { data, error } = useQuery({ queryKey: keys.settings, queryFn: api.settings });
  if (error) return <ErrorBox error={error} />;
  if (!data) return <div className="text-muted">Loading…</div>;
  const sim = asObj(data.simulation);
  const strat = asObj(data.strategy);
  return (
    <div className="space-y-4">
      <div className="rounded border border-line bg-panel px-3 py-2 text-[12px] text-muted">
        Read-only. Configure via <code className="text-text">.env</code> and restart the backend. Live trading is
        <span className="font-semibold text-down"> disabled</span> and has no implementation; API keys are never shown here.
      </div>
      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Data provider"><Entries obj={asObj(data.ingestion)} /></Panel>
        <Panel title="Risk thresholds"><Entries obj={asObj(data.risk)} /></Panel>
        <Panel title={`Strategy ${strat.active ? "" : "· not active yet (Phase 4)"}`}><Entries obj={asObj(strat.params)} /></Panel>
        <Panel title={`Paper execution assumptions ${sim.active ? "" : "· not active yet (Phase 4)"}`}><Entries obj={asObj(sim.params)} /></Panel>
      </div>
    </div>
  );
}
