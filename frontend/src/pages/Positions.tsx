import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { formatPct, formatPrice, formatSignedSol, formatSol, formatTime, lamportsToSol } from "../services/format";
import { Empty, ErrorBox, Panel, td, th } from "../components/ui";

export function Positions() {
  const { data, error } = useQuery({ queryKey: keys.positions, queryFn: api.positions, refetchInterval: 10_000 });
  return (
    <Panel title="Paper positions · simulated">
      {error ? <ErrorBox error={error} /> : !data?.length ? (
        <Empty>No simulated positions yet. The paper strategy and execution engine arrive in Phase 4; parameters are visible under Settings.</Empty>
      ) : (
        <table className="w-full text-[12px]">
          <thead className="border-b border-line"><tr>{["Token", "Status", "Size (SOL)", "Entry", "Current", "Unrealized", "TP / SL", "Opened", "Exit reason"].map((h) => <th key={h} className={th}>{h}</th>)}</tr></thead>
          <tbody>
            {data.map((p) => {
              const unreal = p.entry_price_sol && p.current_price_sol ? ((p.current_price_sol - p.entry_price_sol) / p.entry_price_sol) * 100 : null;
              return (
                <tr key={p.id} onClick={() => (location.hash = `#/token/${p.mint}`)} className="cursor-pointer border-b border-line/60 hover:bg-panel-2">
                  <td className={td}>{p.symbol ?? p.mint.slice(0, 6)}</td>
                  <td className={td}>{p.status}</td>
                  <td className={`${td} num`}>{formatSol(lamportsToSol(p.size_lamports))}</td>
                  <td className={`${td} num`}>{formatPrice(p.entry_price_sol)}</td>
                  <td className={`${td} num`}>{formatPrice(p.current_price_sol)}</td>
                  <td className={`${td} num ${unreal == null ? "" : unreal >= 0 ? "text-up" : "text-down"}`}>{formatPct(unreal)}</td>
                  <td className={`${td} num`}>{formatPct(p.take_profit_pct, 0)} / {formatPct(p.stop_loss_pct, 0)}</td>
                  <td className={`${td} num`}>{formatTime(p.opened_at)}</td>
                  <td className={td}>{p.exit_reason ?? "—"} {p.realized_pnl_lamports != null && <span className="num">({formatSignedSol(lamportsToSol(p.realized_pnl_lamports))})</span>}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </Panel>
  );
}
