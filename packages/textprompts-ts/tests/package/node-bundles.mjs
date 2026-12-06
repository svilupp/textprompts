import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";

writeFileSync("bundle-prompt.txt", "Hello {name}");
writeFileSync("node-entry.mjs", `
import assert from "node:assert/strict";
import { Prompt, FileMissingError, MissingMetadataError, loadPrompt, setMetadata } from "textprompts";
async function main() {
  setMetadata("allow");
  const loaded = await loadPrompt("bundle-prompt.txt");
  const prompt = await Prompt.fromPath("bundle-prompt.txt");
  assert.equal(loaded.format({ name: "Ada" }), "Hello Ada");
  assert.equal(prompt.format({ name: "Ada" }), "Hello Ada");
  assert.ok(prompt instanceof Prompt);
  setMetadata("strict");
  await assert.rejects(Prompt.fromPath("bundle-prompt.txt"), MissingMetadataError);
  assert.equal((await Prompt.fromPath("bundle-prompt.txt", { metadata: "allow" })).format({ name: "Ada" }), "Hello Ada");
  await assert.rejects(Prompt.fromPath("missing.txt"), FileMissingError);
}
main().catch((error) => { console.error(error); process.exitCode = 1; });
`);
for (const [format, ext] of [["esm", "mjs"], ["cjs", "cjs"]]) {
  execFileSync(process.env.TEXTPROMPTS_ESBUILD, ["node-entry.mjs", "--bundle", "--platform=node", `--format=${format}`, "--external:smol-toml", "--external:yaml", `--outfile=node-bundle.${ext}`], { stdio: "pipe" });
  execFileSync(process.execPath, [`node-bundle.${ext}`], { stdio: "pipe" });
  console.log(`${format}: installed downstream Node bundle preserves fromPath, loadPrompt, classes, configuration and typed errors`);
}
