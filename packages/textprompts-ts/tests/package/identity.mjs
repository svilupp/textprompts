import assert from "node:assert/strict";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);

for (const [format, root, core] of [
  ["ESM", await import("textprompts"), await import("textprompts/core")],
  ["CJS", require("textprompts"), require("textprompts/core")],
]) {
  assert.equal(root.Prompt, core.Prompt);
  assert.equal(root.TextPromptsError, core.TextPromptsError);
  assert.equal(root.MissingMetadataError, core.MissingMetadataError);
  core.setMetadata("strict");
  assert.equal(root.getMetadata(), "strict");
  assert.throws(() => root.Prompt.fromString("Body"), core.MissingMetadataError);
  root.setMetadata("allow");
  assert.equal(core.getMetadata(), "allow");
  const prompt = core.Prompt.fromString("Hello {name}");
  await root.savePrompt(`${format}.txt`, prompt);
  const loaded = await core.Prompt.fromPath(`${format}.txt`);
  assert.ok(loaded instanceof root.Prompt);
  assert.equal(loaded.format({ name: "reader" }), "Hello reader");
  console.log(`${format}: root/core classes, configuration, save and fromPath exchange pass`);
}
