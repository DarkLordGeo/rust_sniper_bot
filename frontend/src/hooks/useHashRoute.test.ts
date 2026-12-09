import { expect, it } from "vitest";
import { parseHash } from "./useHashRoute";

it("parses dashboard routes", () => {
  expect(parseHash("")).toEqual({ page: "overview" });
  expect(parseHash("#/launches")).toEqual({ page: "launches" });
  expect(parseHash("#/token/AbC123")).toEqual({ page: "token", mint: "AbC123" });
  expect(parseHash("#/token")).toEqual({ page: "launches" });
  expect(parseHash("#/nope")).toEqual({ page: "overview" });
});
