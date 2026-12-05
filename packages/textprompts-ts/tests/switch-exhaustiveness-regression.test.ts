import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

const header = `---
title = "Coverage"
description = "Coverage"
version = "1"
[flags.tier]
type = "enum"
values = ["free", "pro"]
description = "Plan"
---
`;

test("all 36 switch pairs validate each occurrence independently", () => {
  const variants: { body: string; valid: boolean }[] = [];
  for (const cases of [["free"], ["pro"], ["free", "pro"]]) {
    for (const fallback of [false, true]) {
      variants.push({
        body: `{switch tier}${cases.map((value) => `{case ${value}}${value.toUpperCase()}`).join("")}${fallback ? "{else}OTHER" : ""}{end}`,
        valid: fallback || cases.length === 2,
      });
    }
  }
  for (const left of variants) {
    for (const right of variants) {
      const load = () => Prompt.fromString(header + left.body + "|" + right.body, { metadata: "strict" });
      if (left.valid && right.valid) {
        for (const tier of ["free", "pro"]) {
          expect(load().format({ flags: { tier } }).split("|").every(Boolean)).toBe(true);
        }
      } else {
        expect(load).toThrow(expect.objectContaining({ code: "E_NON_EXHAUSTIVE_SWITCH" }));
      }
    }
  }
});
