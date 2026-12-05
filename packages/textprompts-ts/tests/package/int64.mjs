import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);

for (const [format, api] of [["ESM", await import("textprompts")], ["CJS", require("textprompts")]]) {
  for (const frontmatterFormat of ["toml", "yaml"]) {
    const sep = frontmatterFormat === "toml" ? " = " : ": ";
    const header = [["small", "12345"], ["large", "9007199254740993"], ["min", "-9223372036854775808"], ["max", "9223372036854775807"]].map(([key, value]) => `${key}${sep}${value}`).join("\n");
    writeFileSync("i64.txt", `---\n${header}\n---\nBody`);
    const prompt = await api.loadPrompt("i64.txt", { metadata: "allow", frontmatterFormat });
    assert.equal(prompt.meta.extras.small, 12345);
    assert.equal(prompt.meta.extras.large, 9007199254740993n);
    assert.equal(prompt.meta.extras.min, -9223372036854775808n);
    assert.equal(prompt.meta.extras.max, 9223372036854775807n);
    for (const output of ["toml", "yaml"]) {
      await api.savePrompt("saved.txt", prompt, { format: output });
      const loaded = await api.loadPrompt("saved.txt", { metadata: "allow", frontmatterFormat: output });
      assert.deepEqual(loaded.meta.extras, prompt.meta.extras);
    }
    for (const entry of ["cli.cjs", "cli.mjs"]) {
      const json = execFileSync(process.execPath, [`node_modules/textprompts/dist/${entry}`, "--metadata", "allow", "--json", "--frontmatter-format", frontmatterFormat, "i64.txt"], { encoding: "utf8" });
      assert.doesNotThrow(() => JSON.parse(json));
      for (const token of ["12345", "9007199254740993", "-9223372036854775808", "9223372036854775807"]) {
        assert.ok(json.includes(`: ${token}`), `missing exact numeric token ${token}`);
        assert.ok(!json.includes(`"${token}"`), `integer serialized as string ${token}`);
      }
    }
  }
  console.log(`${format}: installed YAML/TOML signed-64-bit values, both savers and both CLI bundles preserve exact integer tokens`);
}
