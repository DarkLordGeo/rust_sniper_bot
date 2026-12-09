import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, keys } from "../services/api";
import { useNow } from "../hooks/useNow";
import { formatAge, formatInt, formatPct, formatPrice, formatSol, formatTime } from "../services/format";
import { Address, CheckIcon, Empty, ErrorBox, Panel, Progress, RiskScore, SourceTag, VerdictBadge, explorer, td, th } from "../components/ui";

function Row({ k, children }: { k: string; children: ReactNode }) {
  return <div className="flex items-center justify-between gap-4 py-1"><span className="text-muted">{k}</span><span className="text-right">{children}</span></div>;
}

const yesNo = (v: boolean | null) => (v == null ? <span className="text-muted">unknown</span> : v ? "yes" : "no");

export function TokenDetail({ mint }: { mint: string }) {
  const now = useNow();
  const { data, error, isLoading } = useQuery({ queryKey: keys.token(mint), queryFn: () => api.token(mint) });
  if (error) return <ErrorBox error={error} />;
  if (isLoading || !data) return <div className="text-muted">Loading…</div>;
  const { token: t, risk, events } = data;
  const safeUri = /^(https:\/\/|ipfs:\/\/|ar:\/\/)/.test(t.uri) && t.source !== "demo";

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-3">
        <a href="#/launches" className="text-muted hover:text-text">← launches</a>
        <h1 className="text-xl font-semibold">{t.symbol || "—"}</h1>
        <span className="text-muted">{t.name}</span>
        <SourceTag source={t.source} />
        <Address value={t.mint} n={6} href={explorer(t.source, "token", t.mint)} />
        <span className="num text-muted">age {formatAge(t.created_at, now)}</span>
        <span className="ml-auto flex items-center gap-2">Risk <RiskScore score={risk?.score ?? null} /> <VerdictBadge verdict={risk?.verdict ?? null} /></span>
      </div>

      <div className="grid gap-4 lg:grid-cols-3">
        <Panel title="Bonding curve">
          <div className="p-3 text-[12px]">
            <Row k="Progress"><Progress pct={t.progress_pct} /></Row>
            <Row k="Price (SOL)"><span className="num">{formatPrice(t.price_sol)}</span></Row>
            <Row k="Market cap (SOL)"><span className="num">{formatSol(t.market_cap_sol, 2)}</span></Row>
            {t.sol_quoted ? (
              <>
                <Row k="Real SOL (liquidity)"><span className="num">{formatSol(t.liquidity_sol, 4)}</span></Row>
                <Row k="Virtual SOL"><span className="num">{formatSol(t.virtual_sol_reserves / 1e9, 4)}</span></Row>
              </>
            ) : (
              <Row k="Virtual quote (raw units)"><span className="num">{formatInt(t.virtual_sol_reserves)}</span></Row>
            )}
            <Row k="Virtual tokens"><span className="num">{formatInt(Math.round(t.virtual_token_reserves / 1e6))}</span></Row>
            <Row k="Real tokens"><span className="num">{formatInt(Math.round(t.real_token_reserves / 1e6))}</span></Row>
            <Row k="Supply"><span className="num">{formatInt(Math.round(t.token_total_supply / 1e6))}</span></Row>
            <Row k="Complete">{t.curve_complete ? "yes (migrating)" : "no"}</Row>
            <Row k="Curve account"><Address value={t.bonding_curve} href={explorer(t.source, "account", t.bonding_curve)} /></Row>
            {!t.sol_quoted && <p className="mt-2 text-[11px] text-warn">Paired with a non-SOL quote mint: SOL price, market cap and liquidity are not computed.</p>}
            <p className="mt-2 text-[11px] text-muted">Values as of creation. Live curve updates arrive with trade-event ingestion (Phase 2b).</p>
          </div>
        </Panel>
        <Panel title="Token & creator">
          <div className="p-3 text-[12px]">
            <Row k="Creator"><Address value={t.creator} href={explorer(t.source, "account", t.creator)} /></Row>
            <Row k="Deployer (signer)"><Address value={t.deployer} href={explorer(t.source, "account", t.deployer)} /></Row>
            <Row k="Token program">{t.token_program?.startsWith("Tokenz") ? "Token-2022" : t.token_program ? "SPL Token" : <span className="text-muted">unknown</span>}</Row>
            <Row k="Quote">{t.quote_mint == null || t.quote_mint === "11111111111111111111111111111111" ? "SOL" : <Address value={t.quote_mint} />}</Row>
            <Row k="Mint authority">{t.authorities_checked_at ? (t.mint_authority ? <Address value={t.mint_authority} /> : "revoked") : <span className="text-muted">not fetched</span>}</Row>
            <Row k="Freeze authority">{t.authorities_checked_at ? (t.freeze_authority ? <Address value={t.freeze_authority} /> : "revoked") : <span className="text-muted">not fetched</span>}</Row>
            <Row k="Mayhem mode">{yesNo(t.is_mayhem_mode)}</Row>
            <Row k="Holder rewards">{yesNo(t.is_holder_reward)}</Row>
            <Row k="Metadata URI">{safeUri ? <a className="inline-block max-w-48 truncate align-bottom text-accent" href={t.uri} target="_blank" rel="noopener noreferrer">{t.uri}</a> : <span className="inline-block max-w-48 truncate align-bottom text-muted" title={t.uri}>{t.uri || "(empty)"}</span>}</Row>
            <Row k="Created (on-chain)"><span className="num">{new Date(t.created_at).toLocaleString()}</span></Row>
            <Row k="Slot"><span className="num">{formatInt(t.create_slot)}</span></Row>
          </div>
        </Panel>
        <Panel title={`Risk assessment ${risk ? `· ${risk.engine_version}` : ""}`}>
          {!risk ? <Empty>Not assessed yet.</Empty> : (
            <div className="space-y-3 p-3 text-[12px]">
              <div className="flex gap-6">
                <div><div className="text-muted">Score</div><div className="text-2xl"><RiskScore score={risk.score} /></div></div>
                <div><div className="text-muted">Confidence</div><div className="num text-2xl">{formatPct(risk.confidence * 100, 0)}</div></div>
                <div><div className="text-muted">Verdict</div><div className="mt-2"><VerdictBadge verdict={risk.verdict} /></div></div>
              </div>
              {risk.rejection_reasons.length > 0 && (
                <div className="rounded border border-down/30 bg-down/10 p-2 text-down">{risk.rejection_reasons.map((r) => <div key={r}>✕ {r}</div>)}</div>
              )}
              {risk.missing_information.length > 0 && (
                <div className="rounded border border-warn/30 bg-warn/5 p-2">
                  <div className="mb-1 font-semibold text-warn">Missing information ({risk.missing_information.length})</div>
                  {risk.missing_information.map((m) => <div key={m} className="text-muted">? {m}</div>)}
                </div>
              )}
            </div>
          )}
        </Panel>
      </div>

      {risk && (
        <Panel title="Risk findings">
          <table className="w-full text-[12px]">
            <thead className="border-b border-line"><tr><th className={th}></th><th className={th}>Check</th><th className={th}>Severity</th><th className={th}>Points</th><th className={th}>Detail</th></tr></thead>
            <tbody>
              {risk.findings.map((f) => (
                <tr key={f.check} className="border-b border-line/60">
                  <td className={td}><CheckIcon status={f.status} /></td>
                  <td className={td}>{f.title}</td>
                  <td className={`${td} text-muted`}>{f.status === "unknown" ? "—" : f.severity}</td>
                  <td className={`${td} num`}>{f.points || ""}</td>
                  <td className="px-3 py-1.5 text-muted">{f.detail}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Panel>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        <Panel title="Price chart"><Empty>No price history yet: trade-event ingestion is the next phase. Nothing is interpolated or invented.</Empty></Panel>
        <Panel title="Holder distribution"><Empty>Not fetched yet (Phase 3: getTokenLargestAccounts). Treated as unknown by the risk engine.</Empty></Panel>
      </div>

      <Panel title={`Event history · ${events.length}`}>
        <table className="w-full text-[12px]">
          <thead className="border-b border-line"><tr><th className={th}>Received</th><th className={th}>Type</th><th className={th}>Slot</th><th className={th}>Signature</th><th className={th}>Source</th></tr></thead>
          <tbody>
            {events.map((e) => (
              <tr key={e.id} className="border-b border-line/60">
                <td className={`${td} num`}>{formatTime(e.received_at)}</td>
                <td className={td}>{e.event_type}</td>
                <td className={`${td} num`}>{formatInt(e.slot)}</td>
                <td className={td}><Address value={e.signature} n={8} href={explorer(e.source, "tx", e.signature)} /></td>
                <td className={td}><SourceTag source={e.source} /></td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
    </div>
  );
}
