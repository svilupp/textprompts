import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

test("ordinary JSON coercion properties stay data in records and nested arrays", () => {
  const prompt = Prompt.fromString("{value}");
  for (const [json, expected] of [
    ['{"toString":"plain data"}', "[object Object]"],
    ['[{"toString":"plain data"}]', "[object Object]"],
    ['[null,[{"toString":null,"valueOf":42}],[],true]', ",[object Object],,true"],
  ] as const) {
    for (const target of [prompt, prompt.prompt]) {
      expect(target.format({ value: JSON.parse(json) })).toBe(expected);
    }
  }
});

test("null-prototype records are portable and other object types retain native coercion", () => {
  const prompt = Prompt.fromString("{value}");
  const record = Object.assign(Object.create(null), { toString: "plain data" });
  expect(prompt.format({ value: record })).toBe("[object Object]");
  class Custom {
    toString() { return "custom"; }
  }
  expect(prompt.format({ value: new Custom() })).toBe("custom");
});

test("array rendering preserves empty fields and repeated or recursive references", () => {
  const prompt = Prompt.fromString("{value}");
  const nested = [1, null, false];
  const recursive: unknown[] = [1];
  recursive.push(recursive, 2);
  const value = [nested, , nested, recursive, undefined];
  expect(prompt.format({ value })).toBe(String(value));
});
