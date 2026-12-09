import { describe, expect, it } from "vitest";
import { formatAge, formatPrice, formatSignedSol, shortAddr } from "./format";

describe("formatPrice", () => {
  it("uses subscript zero notation for tiny prices", () => {
    expect(formatPrice(2.7958993476234855e-8)).toBe("0.0₇2796");
    expect(formatPrice(0.00012)).toBe("0.0₃12");
    expect(formatPrice(9.99996e-8)).toBe("0.0₆1"); // rounds up across a power of ten
    expect(formatPrice(1e-7)).toBe("0.0₆1");
  });
  it("handles unknown, zero and normal values", () => {
    expect(formatPrice(null)).toBe("—");
    expect(formatPrice(0)).toBe("0");
    expect(formatPrice(0.0123)).toBe("0.0123");
    expect(formatPrice(12.5)).toBe("12.5");
  });
});

describe("formatAge", () => {
  const now = Date.parse("2026-01-01T12:00:00Z");
  it("formats seconds, minutes, hours, days", () => {
    expect(formatAge("2026-01-01T11:59:50Z", now)).toBe("10s");
    expect(formatAge("2026-01-01T11:55:00Z", now)).toBe("5m");
    expect(formatAge("2026-01-01T10:30:00Z", now)).toBe("1h 30m");
    expect(formatAge("2025-12-29T12:00:00Z", now)).toBe("3d");
    expect(formatAge("2026-01-01T12:00:05Z", now)).toBe("0s");
  });
});

it("signs P&L and shortens addresses", () => {
  expect(formatSignedSol(1.5)).toBe("+1.500");
  expect(formatSignedSol(-0.25)).toBe("-0.250");
  expect(formatSignedSol(null)).toBe("—");
  expect(shortAddr("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P")).toBe("6EF8…wF6P");
});
