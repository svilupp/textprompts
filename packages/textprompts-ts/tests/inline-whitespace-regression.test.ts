import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

test("whitespace between neighboring tags preserves inline form", () => {
  for (const gap of [" ", "\t", "  \t"]) {
    const prompt = Prompt.fromString(`{first}${gap}{if show}${gap}{last}${gap}{end}`);
    expect(prompt.format({ first: "A", last: "B", flags: { show: true } })).toBe(`A${gap}${gap}B${gap}`);
    expect(prompt.format({ first: "A", last: "B", flags: { show: false } })).toBe(`A${gap}`);
  }
  expect(Prompt.fromString("{if show}\nYES\n{end}").format({ flags: { show: true } })).toBe("YES\n");
});
