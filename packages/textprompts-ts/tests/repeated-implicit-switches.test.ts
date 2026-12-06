import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

const shapes = [["free"], ["pro"], ["free", "pro"]].flatMap((cases) =>
  [false, true].map((fallback) => ({ cases, fallback })),
);
const switchBody = ({ cases, fallback }: (typeof shapes)[number]) =>
  "{switch tier}" + cases.map((value) => `{case ${value}}${value}`).join("") +
  (fallback ? "{else}OTHER" : "") + "{end}";

test("each of 108 repeated-switch combinations agrees with independent evaluation", () => {
  for (const left of shapes) for (const right of shapes) for (const tier of ["free", "pro", "trial"]) {
    const prompt = Prompt.fromString(`${switchBody(left)}|${switchBody(right)}`);
    const acceptable = [left, right].every(({ cases, fallback }) => cases.includes(tier) || fallback);
    for (const renderer of [prompt.format.bind(prompt), prompt.prompt.format.bind(prompt.prompt)]) {
      if (acceptable) {
        expect(renderer({ flags: { tier } })).toBe([left, right].map(({ cases }) => cases.includes(tier) ? tier : "OTHER").join("|"));
      } else {
        expect(() => renderer({ flags: { tier } })).toThrow(expect.objectContaining({ code: "E_INVALID_FLAG_VALUE" }));
      }
    }
  }
});

test("inactive switch occurrences still require a matching case", () => {
  const prompt = Prompt.fromString("{if active}{switch tier}{case pro}PRO{end}{end}|{switch tier}{case free}FREE{else}OTHER{end}");
  expect(() => prompt.format({ flags: { active: false, tier: "free" } })).toThrow(expect.objectContaining({ code: "E_INVALID_FLAG_VALUE" }));
});
