import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

test("inline keyword source lines are compared with their opener", () => {
  for (const body of [
    "Start {if show}a\n{last}{end}",
    "Start {if show}a\n{last}{else}b{end}",
    "Start {if show}a\n{if inner}X{end}{end}",
    "Start {switch tier}{case free}a\n{last}{end}",
    "Start {switch tier}{case free}a\n{last}{else}b{end}",
    "Start {switch tier}{case free}a\n{last}{case pro}b{end}",
  ]) {
    expect(() => Prompt.fromString(body)).toThrow(expect.objectContaining({ code: "E_MIXED_FORM", line: 2 }));
    expect(Prompt.fromString(body.replace("\n", "")).format({ last: "Z", flags: { show: true, inner: true, tier: "free" } }).startsWith("Start ")).toBe(true);
  }
});
