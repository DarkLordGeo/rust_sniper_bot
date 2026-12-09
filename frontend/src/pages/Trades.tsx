import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { formatPrice, formatSignedSol, formatSol, formatTime, lamportsToSol } from "../services/format";
import { Empty, ErrorBox, Panel, td, th } from "../components/ui";

export function Trades() {
  const { data, error } = useQuery({ queryKey: keys.trades, queryFn: api.trades, refetchInterval: 10_000 });
  return (
    <Panel title="Trade history · simulated">
      {error ? <ErrorBox error={error} /> : !data?.length ? (
        <Empty>No simulated trades yet. Every trade shown here will be a simulation; the database rejects non-simulated rows.</Empty>
      ) : (
        <table className="w-full text-[12px]">
          <thead className="border-b border-line"><tr>{["Time", "Side", "Status", "Size (SOL)", "Quoted", "Fill", "Slippage", "Fees (SOL)", "Delay", "Exit reason", "Realized"].map((h) => <th key={h} className={th}>{h}</th>)}</tr></thead>
          <tbody>
            {data.map((t) => (
              <tr key={t.id} className="border-b border-line/60">
                <td className={`${td} num`}>{formatTime(t.executed_at)}</td>
                <td className={`${td} font-semibold ${t.side === "buy" ? "text-up" : "text-down"}`}>{t.side.toUpperCase()}</td>
                <td className={td}>{t.status}{t.failure_reason && <span className="text-down"> · {t.failure_reason}</span>}</td>
                <td className={`${td} num`}>{formatSol(lamportsToSol(t.filled_lamports ?? t.requested_lamports))}</td>
                <td className={`${td} num`}>{formatPrice(t.quoted_price_sol)}</td>
                <td className={`${td} num`}>{formatPrice(t.fill_price_sol)}</td>
                <td className={`${td} num`}>{t.slippage_bps == null ? "—" : `${(t.slippage_bps / 100).toFixed(2)}%`}</td>
                <td className={`${td} num`}>{formatSol(lamportsToSol((t.trade_fee_lamports ?? 0) + (t.network_fee_lamports ?? 0)), 5)}</td>
                <td className={`${td} num`}>{t.execution_delay_ms == null ? "—" : `${t.execution_delay_ms}ms`}</td>
                <td className={td}>{t.exit_reason ?? "—"}</td>
                <td className={`${td} num`}>{formatSignedSol(lamportsToSol(t.realized_pnl_lamports))}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Panel>
  );
}
