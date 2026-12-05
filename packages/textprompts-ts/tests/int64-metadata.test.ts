import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { loadPrompt, Prompt, savePrompt, stringifyMetadata } from "../src/index";

const values = [12345, Number.MAX_SAFE_INTEGER, Number.MIN_SAFE_INTEGER, 9007199254740993n, -9007199254740993n, 9223372036854775807n, -9223372036854775808n];
for (const input of ["toml", "yaml"] as const) {
  test(`${input} signed 64-bit metadata remains exact through both savers and JSON`, async () => {
    const separator = input === "toml" ? " = " : ": ";
    const lines = values.map((value, i) => `value${i}${separator}${value}`);
    lines.push(`items${separator}[${values.join(", ")}]`);
    const prompt = Prompt.fromString(`---\n${lines.join("\n")}\n---\nBody`, { frontmatterFormat: input });
    for (const [i, value] of values.entries()) expect(prompt.meta.extras[`value${i}`]).toBe(value);
    expect(prompt.meta.extras.items).toEqual(values);
    const json = stringifyMetadata(prompt.meta);
    for (const [i, value] of values.entries()) expect(json).toContain(`"value${i}": ${value}`);
    expect(JSON.parse(json).value0).toBeUndefined(); // extras remain nested under their public key
    expect(JSON.parse(json).extras.value0).toBe(12345);
    const dir = await mkdtemp(join(tmpdir(), "textprompts-i64-"));
    try {
      for (const output of ["toml", "yaml"] as const) {
        const path = join(dir, `${output}.txt`);
        await savePrompt(path, prompt, { format: output });
        const loaded = await loadPrompt(path, { metadata: "allow", frontmatterFormat: output });
        expect(loaded.meta.extras).toEqual(prompt.meta.extras);
        expect(loaded.toString()).toBe("Body");
      }
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });
}

test("large integers nested in maps and declaration extras are preserved", async () => {
  const prompt = Prompt.fromString(`---
settings:
  nested:
    ids: [9007199254740993, -9223372036854775808]
flags:
  enabled:
    type: boolean
    count: 9223372036854775807
variables:
  name:
    count: -9007199254740993
---
{name}{if enabled}YES{end}`, { frontmatterFormat: "yaml" });
  const dir = await mkdtemp(join(tmpdir(), "textprompts-i64-nested-"));
  try {
    for (const format of ["toml", "yaml"] as const) {
      const path = join(dir, `${format}.txt`);
      await savePrompt(path, prompt, { format });
      const loaded = await loadPrompt(path, { metadata: "allow" });
      expect(loaded.meta.extras).toEqual(prompt.meta.extras);
      expect(loaded.meta.flags.enabled?.extras.count).toBe(9223372036854775807n);
      expect(loaded.meta.variables.name?.extras.count).toBe(-9007199254740993n);
      expect(loaded.format({ name: "Ada", flags: { enabled: true } })).toBe("AdaYES");
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("ordinary metadata JSON retains native JSON semantics", () => {
  const prompt = new Prompt({ path: "x", prompt: "Body", meta: { title: "T", extras: { small: 12345, nested: [true, "quoted \"value\"", null], date: new Date("2024-01-01Z") } } });
  expect(stringifyMetadata(prompt.meta)).toBe(JSON.stringify(prompt.meta, null, 2));
});

test("sparse metadata arrays emit JSON nulls alongside bigint tokens", () => {
  const mixed = Array<number | bigint>(4);
  mixed[0] = 1;
  mixed[2] = 9007199254740993n;
  const prompt = new Prompt({
    path: "sparse",
    prompt: "Body",
    meta: { extras: { empty: Array(2), mixed } },
  });
  const expected = JSON.stringify(
    prompt.meta,
    (_key, value) => typeof value === "bigint" ? "INT64" : value,
    2,
  ).replace('"INT64"', "9007199254740993");
  expect(stringifyMetadata(prompt.meta)).toBe(expected);
  expect(JSON.parse(expected).extras.empty).toEqual([null, null]);
});
