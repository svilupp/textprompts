import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);

if (!process.argv[2]) {
  for (const order of ["esm", "cjs", "esm-core", "cjs-core"]) process.stdout.write(execFileSync(process.execPath, [process.argv[1], order], { encoding: "utf8" }));
} else {
  if (process.argv[2].endsWith("-core")) {
    const core = process.argv[2].startsWith("esm") ? await import("textprompts/core") : require("textprompts/core");
    writeFileSync("core-first.txt", "Hello {name}");
    core.setMetadata("strict");
    await assert.rejects(core.Prompt.fromPath("core-first.txt"), core.MissingMetadataError);
    core.setMetadata("allow");
    assert.ok((await core.Prompt.fromPath("core-first.txt")) instanceof core.Prompt);
  }
  const esm = async () => [await import("textprompts"), await import("textprompts/core")];
  const cjs = () => [require("textprompts"), require("textprompts/core")];
  const apis = process.argv[2].startsWith("esm") ? [...await esm(), ...cjs()] : [...cjs(), ...await esm()];
  for (const api of apis) {
    for (const name of ["Prompt", "TextPromptsError", "ParseError", "FrontmatterError", "SemanticError", "FormatError", "MissingMetadataError", "InvalidMetadataError", "MalformedHeaderError", "FileMissingError"]) assert.equal(api[name], apis[0][name], name);
  }
  for (const setter of apis) {
    setter.setMetadata("strict");
    for (const api of apis) {
      assert.equal(api.getMetadata(), "strict");
      assert.throws(() => api.parseString("Body", "test.txt"), apis[0].MissingMetadataError);
    }
    setter.skipMetadata({ skipWarning: true });
    for (const api of apis) {
      assert.equal(api.getMetadata(), "ignore");
      assert.equal(api.warnOnIgnoredMetadata(), false);
    }
    setter.setMetadata("allow");
    for (const api of apis) {
      const prompt = api.parseString("{switch tier}{case free}FREE{else}OTHER{end}", "test.txt");
      assert.ok(prompt instanceof apis[0].Prompt);
      for (const root of apis.filter((candidate) => candidate.savePrompt)) {
        await root.savePrompt("mixed.txt", prompt);
        const reloaded = await root.loadPrompt("mixed.txt");
        assert.equal(reloaded.format({ flags: { tier: "trial" } }), "OTHER");
        assert.ok(reloaded instanceof api.Prompt);
      }
    }
  }
  console.log(`${process.argv[2]} first: mixed ESM/CJS root/core share classes, metadata defaults, warnings and inferred-flag provenance`);
}
