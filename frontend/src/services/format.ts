const SUB = "₀₁₂₃₄₅₆₇₈₉";

/** Compact SOL price: 0.00000002796 -> "0.0₇2796" (leading-zero count as subscript). */
export function formatPrice(v: number | null | undefined): string {
  if (v == null || !Number.isFinite(v)) return "—";
  if (v === 0) return "0";
  if (v >= 1) return v.toLocaleString("en-US", { maximumFractionDigits: 4 });
  if (v >= 0.001) return v.toFixed(6).replace(/0+$/, "");
  let exp = Math.floor(Math.log10(v)); // e.g. 2.79e-8 -> -8
  let mantissa = Math.round(v * 10 ** (-exp + 3)); // 4 significant digits
  if (mantissa >= 10_000) {
    // rounding carried into the next power of ten
    exp += 1;
    mantissa = 1000;
  }
  const zeros = -exp - 1; // zeros between "0." and the first significant digit
  const digits = String(mantissa).replace(/0+$/, "") || "0";
  const sub = String(zeros).split("").map((d) => SUB[Number(d)]).join("");
  return `0.0${sub}${digits}`;
}

export function formatSol(v: number | null | undefined, digits = 3): string {
  if (v == null || !Number.isFinite(v)) return "—";
  return v.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export function formatSignedSol(v: number | null | undefined): string {
  if (v == null || !Number.isFinite(v)) return "—";
  const s = formatSol(Math.abs(v), 3);
  return v > 0 ? `+${s}` : v < 0 ? `-${s}` : s;
}

export function formatPct(v: number | null | undefined, digits = 1): string {
  if (v == null || !Number.isFinite(v)) return "—";
  return `${v.toFixed(digits)}%`;
}

export function formatAge(fromIso: string, now: number = Date.now()): string {
  const s = Math.max(0, Math.floor((now - Date.parse(fromIso)) / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h ${m % 60}m`;
  return `${Math.floor(h / 24)}d`;
}

export function shortAddr(a: string | null | undefined, n = 4): string {
  if (!a) return "—";
  return a.length <= n * 2 + 1 ? a : `${a.slice(0, n)}…${a.slice(-n)}`;
}

export function formatTime(iso: string): string {
  return new Date(iso).toLocaleTimeString("en-GB", { hour12: false });
}

export function formatInt(v: number | null | undefined): string {
  return v == null ? "—" : v.toLocaleString("en-US");
}

export const LAMPORTS = 1_000_000_000;
export const lamportsToSol = (l: number | null | undefined) => (l == null ? null : l / LAMPORTS);
