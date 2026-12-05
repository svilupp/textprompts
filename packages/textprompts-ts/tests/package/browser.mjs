import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

writeFileSync("browser-entry.mjs", String.raw`
import { Prompt } from "textprompts/core";
export function probe() {
  const toml = Prompt.fromString('---\ntitle = "Browser"\ndescription = "test"\nversion = "1"\n[settings]\ntone = "warm"\n---\nHello {name}', { metadata: "strict" });
  if (toml.format({ name: "reader" }) !== "Hello reader") throw new Error("TOML render");
  if (toml.meta.extras.settings.tone !== "warm") throw new Error("nested TOML");
  const yaml = Prompt.fromString("---\nname: YAML\ntags: [a, b]\n---\nHello {name}");
  if (yaml.format({ name: "reader" }) !== "Hello reader") throw new Error("YAML render");
  const large = Prompt.fromString('---\nvalue = 9007199254740993\n---\nBody');
  if (large.meta.extras.value !== 9007199254740993n) throw new Error("large TOML integer");
  const inherited = Prompt.fromString('---\n[flags.constructor]\ntype = "boolean"\n---\n{if constructor}YES{end}');
  if (inherited.format({ flags: { constructor: true } }) !== "YES") throw new Error("literal constructor flag");
  return "Hello reader";
}
`);
execFileSync(process.env.TEXTPROMPTS_ESBUILD, ["browser-entry.mjs", "--bundle", "--platform=browser", "--format=iife", "--global-name=BrowserProbe", "--outfile=browser.js"], { stdio: "pipe" });
const sandbox = {};
runInNewContext(readFileSync("browser.js", "utf8"), sandbox);
assert.equal(sandbox.BrowserProbe.probe(), "Hello reader");
console.log("Browser: installed core bundles without Node polyfills and executes TOML/YAML parsing and rendering");
