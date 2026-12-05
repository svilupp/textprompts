import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
writeFileSync("prompt.txt", '---\ntitle = "Packed"\ndescription = "test"\nversion = "1"\n---\nHello {name}');
writeFileSync("plain.txt", "Hello {name}");
for (const [format, api] of [["ESM", await import("textprompts")], ["CJS", require("textprompts")]]) {
  const control = await api.loadPrompt("prompt.txt", { metadata: "strict" });
  const prompt = await api.Prompt.fromPath("prompt.txt", { metadata: "strict" });
  assert.equal(prompt.format({ name: "reader" }), "Hello reader");
  assert.equal(prompt.toString(), control.toString());
  assert.equal(prompt.meta.title, "Packed");
  assert.ok(prompt instanceof api.Prompt);
  await assert.rejects(api.Prompt.fromPath("plain.txt", { metadata: "strict" }), api.MissingMetadataError);
  await assert.rejects(api.Prompt.fromPath("missing.txt"), api.FileMissingError);
  console.log(`${format}: installed Prompt.fromPath, options, errors and loadPrompt control pass`);
}
