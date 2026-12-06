import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);

const source = `---
title = "Records"
[settings]
tone = "warm"
[settings.nested]
enabled = true
[flags.friendly]
type = "boolean"
options = { tone = "warm" }
[variables.name]
options = { example = "Ada" }
---
{if friendly}Hello {name}{end}`;
writeFileSync("records.txt", source);
for (const [format, root, core] of [
  ["ESM", await import("textprompts"), await import("textprompts/core")],
  ["CJS", require("textprompts"), require("textprompts/core")],
]) {
  for (const prompt of [await root.loadPrompt("records.txt"), core.Prompt.fromString(source)]) {
    assert.equal(Object.getPrototypeOf(prompt.meta.extras.settings), null);
    await root.savePrompt("records-saved.txt", prompt);
    const reloaded = await root.loadPrompt("records-saved.txt", { frontmatterFormat: "toml" });
    assert.deepEqual(reloaded.meta.extras, prompt.meta.extras);
    assert.deepEqual(reloaded.meta.flags, prompt.meta.flags);
    assert.deepEqual(reloaded.meta.variables, prompt.meta.variables);
    assert.equal(reloaded.format({ name: "Ada", flags: { friendly: true } }), "Hello Ada");
    assert.match(readFileSync("records-saved.txt", "utf8"), /settings = \{ tone = "warm", nested = \{ enabled = true \} \}/);
  }
  console.log(`${format}: installed Node/core TOML records survive save and reload`);
}
