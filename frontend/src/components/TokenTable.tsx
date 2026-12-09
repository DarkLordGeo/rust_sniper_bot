import type { Token } from "../types/api";
import { useNow } from "../hooks/useNow";
import { formatAge, formatPct, formatPrice, formatSol, formatTime } from "../services/format";
import { Address, Empty, Progress, RiskScore, SourceTag, VerdictBadge, td, th } from "./ui";

export function TokenTable({ tokens, compact = false }: { tokens: Token[]; compact?: boolean }) {
  const now = useNow();
  if (tokens.length === 0) return <Empty>Waiting for new launches…</Empty>;
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-[12px]">
        <thead className="border-b border-line">
          <tr>
            <th className={th}>Token</th>
            <th className={th}>Age</th>
            {!compact && <th className={th}>Creator</th>}
            <th className={th}>Curve</th>
            {!compact && <th className={th}>Liquidity</th>}
            <th className={th}>MCap (SOL)</th>
            {!compact && <th className={th}>Price (SOL)</th>}
            <th className={th}>Risk</th>
            <th className={th}>Verdict</th>
            {!compact && <th className={th}>Conf.</th>}
            {!compact && <th className={th}>Detected</th>}
          </tr>
        </thead>
        <tbody>
          {tokens.map((t) => (
            <tr key={t.mint} onClick={() => (location.hash = `#/token/${t.mint}`)}
              className={`cursor-pointer border-b border-line/60 hover:bg-panel-2 ${now - Date.parse(t.detected_at) < 2000 ? "row-new" : ""}`}>
              <td className={td}>
                <div className="flex items-center gap-2">
                  <div className="flex h-7 w-7 items-center justify-center rounded bg-panel-2 text-[10px] font-bold text-muted">{t.symbol.slice(0, 2) || "?"}</div>
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5"><span className="font-semibold">{t.symbol || "—"}</span><SourceTag source={t.source} /></div>
                    <div className="max-w-44 truncate text-[11px] text-muted">{t.name || "(no name)"}</div>
                  </div>
                </div>
              </td>
              <td className={`${td} num text-muted`}>{formatAge(t.created_at, now)}</td>
              {!compact && <td className={td} onClick={(e) => e.stopPropagation()}><Address value={t.creator} /></td>}
              <td className={td}><Progress pct={t.progress_pct} /></td>
              {!compact && <td className={`${td} num`}>{formatSol(t.liquidity_sol, 2)}</td>}
              <td className={`${td} num`}>{formatSol(t.market_cap_sol, 2)}</td>
              {!compact && <td className={`${td} num`}>{formatPrice(t.price_sol)}</td>}
              <td className={td}><RiskScore score={t.risk_score} /></td>
              <td className={td}><VerdictBadge verdict={t.risk_verdict} /></td>
              {!compact && <td className={`${td} num text-muted`}>{t.risk_confidence == null ? "—" : formatPct(t.risk_confidence * 100, 0)}</td>}
              {!compact && <td className={`${td} num text-muted`}>{formatTime(t.detected_at)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
