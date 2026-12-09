import { useState, type ReactNode } from "react";
import type { CheckStatus, ConnectionState, Source, Verdict } from "../types/api";
import { shortAddr } from "../services/format";

export function Panel({ title, right, children, className = "" }: { title?: ReactNode; right?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`rounded-md border border-line bg-panel ${className}`}>
      {title && (
        <header className="flex h-9 items-center justify-between border-b border-line px-3">
          <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted">{title}</h2>
          {right}
        </header>
      )}
      {children}
    </section>
  );
}

export function Stat({ label, value, sub, tone }: { label: string; value: ReactNode; sub?: ReactNode; tone?: "up" | "down" | "warn" }) {
  const color = tone === "up" ? "text-up" : tone === "down" ? "text-down" : tone === "warn" ? "text-warn" : "text-text";
  return (
    <div className="rounded-md border border-line bg-panel px-3 py-2.5">
      <div className="text-[10px] font-semibold uppercase tracking-wider text-muted">{label}</div>
      <div className={`num mt-1 text-lg font-semibold ${color}`}>{value}</div>
      {sub && <div className="mt-0.5 text-[11px] text-muted">{sub}</div>}
    </div>
  );
}

const VERDICT: Record<Verdict, { label: string; cls: string; title: string }> = {
  reject: { label: "REJECT", cls: "bg-down/15 text-down border-down/30", title: "Failed a critical check or exceeded the risk threshold" },
  insufficient_data: { label: "NO DATA", cls: "bg-warn/10 text-warn border-warn/30", title: "Not enough verified information to decide. Unknown is not safe." },
  eligible: { label: "PASSED", cls: "bg-up/10 text-up border-up/30", title: "Passed every check we could run. This is NOT a safety guarantee." },
};

export function VerdictBadge({ verdict }: { verdict: Verdict | null }) {
  if (!verdict) return <span className="text-muted">pending</span>;
  const v = VERDICT[verdict];
  return <span title={v.title} className={`rounded border px-1.5 py-0.5 text-[10px] font-bold tracking-wide ${v.cls}`}>{v.label}</span>;
}

export function RiskScore({ score }: { score: number | null }) {
  if (score == null) return <span className="num text-muted">—</span>;
  const cls = score >= 60 ? "text-down" : score >= 25 ? "text-warn" : "text-up";
  return <span className={`num font-semibold ${cls}`}>{score}</span>;
}

export function SourceTag({ source }: { source: Source }) {
  const cls = source === "demo" ? "text-warn border-warn/40" : source === "live" ? "text-up border-up/40" : "text-accent border-accent/40";
  return <span className={`rounded border px-1 text-[9px] font-bold uppercase ${cls}`}>{source}</span>;
}

const STATUS_ICON: Record<CheckStatus, { icon: string; cls: string }> = {
  pass: { icon: "✓", cls: "text-up" },
  warn: { icon: "!", cls: "text-warn" },
  fail: { icon: "✕", cls: "text-down" },
  unknown: { icon: "?", cls: "text-muted" },
};

export function CheckIcon({ status }: { status: CheckStatus }) {
  const s = STATUS_ICON[status];
  return <span className={`inline-flex w-4 justify-center font-bold ${s.cls}`} title={status}>{s.icon}</span>;
}

export function Dot({ state }: { state: ConnectionState | "open" | "closed" }) {
  const cls = state === "connected" || state === "open" ? "bg-up" : state === "connecting" ? "bg-warn animate-pulse" : state === "disabled" ? "bg-muted" : "bg-down";
  return <span className={`inline-block h-2 w-2 rounded-full ${cls}`} />;
}

export function Address({ value, n = 4, href }: { value: string | null; n?: number; href?: string }) {
  const [copied, setCopied] = useState(false);
  if (!value) return <span className="text-muted">—</span>;
  const copy = () => {
    void navigator.clipboard?.writeText(value).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 900);
    });
  };
  return (
    <span className="num inline-flex items-center gap-1">
      {href ? <a className="hover:text-accent" href={href} target="_blank" rel="noopener noreferrer" title={value}>{shortAddr(value, n)}</a> : <span title={value}>{shortAddr(value, n)}</span>}
      <button type="button" onClick={copy} className="text-[10px] text-muted hover:text-text" title="Copy">{copied ? "✓" : "⧉"}</button>
    </span>
  );
}

export function Progress({ pct }: { pct: number | null }) {
  if (pct == null) return <span className="num text-muted">—</span>;
  return (
    <div className="flex items-center gap-2">
      <div className="h-1.5 w-16 overflow-hidden rounded bg-line"><div className="h-full bg-accent" style={{ width: `${Math.min(100, pct)}%` }} /></div>
      <span className="num text-[11px] text-muted">{pct.toFixed(1)}%</span>
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="px-4 py-10 text-center text-[12px] text-muted">{children}</div>;
}

export function ErrorBox({ error }: { error: unknown }) {
  return <div className="m-3 rounded border border-down/30 bg-down/10 px-3 py-2 text-down">{error instanceof Error ? error.message : String(error)}</div>;
}

export const th = "px-3 py-2 text-left text-[10px] font-semibold uppercase tracking-wider text-muted";
export const td = "px-3 py-1.5 whitespace-nowrap";

/** Explorer links only for real chain data; demo addresses do not exist on-chain. */
export function explorer(source: Source, kind: "token" | "account" | "tx", id: string): string | undefined {
  return source === "demo" ? undefined : `https://solscan.io/${kind}/${id}`;
}
