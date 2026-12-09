import type { EngineEvent, EngineStatus, PaperPosition, PaperTrade, Statistics, Token, TokenDetail } from "../types/api";

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

async function get<T>(path: string): Promise<T> {
  const res = await fetch(path, { headers: { accept: "application/json" } });
  if (!res.ok) {
    const body = await res.json().catch(() => null) as { error?: string } | null;
    throw new ApiError(res.status, body?.error ?? `${res.status} ${res.statusText}`);
  }
  return res.json() as Promise<T>;
}

export const api = {
  health: () => get<{ status: string; database: string; ingestion: string; mode: string; provider: string; version: string }>("/health"),
  tokens: (limit = 200) => get<Token[]>(`/api/tokens?limit=${limit}`),
  token: (mint: string) => get<TokenDetail>(`/api/tokens/${encodeURIComponent(mint)}`),
  positions: () => get<PaperPosition[]>("/api/positions"),
  trades: () => get<PaperTrade[]>("/api/trades"),
  statistics: () => get<Statistics>("/api/statistics"),
  settings: () => get<Record<string, unknown>>("/api/settings"),
  engineStatus: () => get<EngineStatus>("/api/engine/status"),
  engineEvents: (limit = 300) => get<EngineEvent[]>(`/api/engine/events?limit=${limit}`),
};

export const keys = {
  tokens: ["tokens"] as const,
  token: (mint: string) => ["token", mint] as const,
  stats: ["statistics"] as const,
  status: ["engine-status"] as const,
  events: ["engine-events"] as const,
  positions: ["positions"] as const,
  trades: ["trades"] as const,
  settings: ["settings"] as const,
};
