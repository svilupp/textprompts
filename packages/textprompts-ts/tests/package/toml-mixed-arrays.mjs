import assert from "node:assert/strict";
import { readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const source = "\n" + [
  '---',
  'title = "Mixed arrays"',
  'version = "1"',
  'description = "Round-trip fixture"',
  '"team.name" = { nested = [1, "two", true, { "x.y" = ["three", 4] }, [], [9223372036854775807]] }',
  '[flags.show]',
  'type = "boolean"',
  'audit = [false, { "a.b" = [2, "note"] }]',
  '[variables.name]',
  'context = [["name", 2], { "x.y" = { ok = true } }]',
  '---',
  'Hello {name}',
].join("\n") + "\n";

for (const [mode, api] of [
  ["ESM", await import("textprompts")],
  ["CJS", require("textprompts")],
]) {
  const input = mode + "-mixed-input.txt";
  const output = mode + "-mixed-output.txt";
  const options = { frontmatterFormat: "toml" };
  await writeFile(input, source.trimStart());
  const initial = await api.loadPrompt(input, options);
  assert.equal(initial.meta.extras["team.name"].nested[3]["x.y"][0], "three");
  assert.equal(initial.meta.extras["team.name"].nested[5][0], 9223372036854775807n);

  await api.savePrompt(output, initial);
  const saved = await api.loadPrompt(output, options);
  assert.deepEqual(saved.meta, initial.meta);
  assert.equal(saved.format({ name: "Ada" }), "Hello Ada\n");
  const preserved = await readFile(output, "utf8");

  const shared = [1, "two"];
  initial.meta.extras.aliases = [shared, shared];
  await api.savePrompt(mode + "-mixed-repeated.txt", initial);
  const repeated = await api.loadPrompt(mode + "-mixed-repeated.txt", options);
  assert.deepEqual(repeated.meta.extras.aliases, [[1, "two"], [1, "two"]]);

  const cycle = [];
  cycle.push(cycle);
  const tableCycle = { back: [] };
  tableCycle.back.push(tableCycle);
  for (const value of [[null], new Array(1), [[undefined]], [Symbol("unsupported")], cycle, tableCycle]) {
    initial.meta.extras.invalid = value;
    await assert.rejects(
      () => api.savePrompt(output, initial),
      { message: /extras key 'invalid'.*unsupported value/, name: "TextPromptsError" },
    );
    assert.equal(await readFile(output, "utf8"), preserved);
  }
  console.log(mode + ": mixed and nested TOML arrays round-trip; six unsupported shapes leave the existing file intact");
}
