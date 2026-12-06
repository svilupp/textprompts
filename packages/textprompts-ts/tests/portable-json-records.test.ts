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

test("portable array rendering ignores unrelated own methods", () => {
  const prompt = Prompt.fromString("{value}");
  const value = Object.assign([JSON.parse('{"toString":"data"}'), null, [1, 2]], {
    map: "data",
  });
  expect(prompt.format({ value })).toBe("[object Object],,1,2");
});

test("objects and arrays keep their explicit native coercion hooks", () => {
  const prompt = Prompt.fromString("{value}");
  const values = [
    { toString: () => "object string" },
    { toString: "data", valueOf: () => 42 },
    Object.assign([1, 2], { toString: () => "array string" }),
    Object.assign([1, 2], { join: () => "array join" }),
    Object.assign([1, 2], { [Symbol.toPrimitive]: () => "array primitive" }),
  ];
  for (const value of values) {
    for (const formatter of [prompt, prompt.prompt]) {
      expect(formatter.format({ value })).toBe(String(value));
      expect(formatter.format({ value: [value] })).toBe(String([value]));
    }
  }
});


test("coercion accessors are read once through both public renderers", () => {
  const prompt = Prompt.fromString("{value}");
  const cases = [
    (hook: () => () => string) => Object.defineProperty({}, "toString", { get: hook }),
    (hook: () => () => string) => Object.defineProperty({ toString: "data" }, "valueOf", { get: hook }),
    (hook: () => () => string) => Object.defineProperty([1, 2], "toString", { get: hook }),
    (hook: () => () => string) => Object.defineProperty([1, 2], "join", { get: hook }),
    (hook: () => () => string) => {
      const prototype = Object.create(Array.prototype);
      Object.defineProperty(prototype, "join", { get: hook });
      return Object.setPrototypeOf([1, 2], prototype);
    },
  ];
  for (const makeValue of cases) {
    for (const formatter of [prompt, prompt.prompt]) {
      for (const nested of [false, true]) {
        let reads = 0;
        const value = makeValue(() => {
          const read = ++reads;
          return () => "read-" + read;
        });
        expect(formatter.format({ value: nested ? [value] : value })).toBe("read-1");
        expect(reads).toBe(1);
      }
    }
  }
});
