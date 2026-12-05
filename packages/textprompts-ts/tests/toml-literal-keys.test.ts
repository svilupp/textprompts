import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { loadPrompt, Prompt, savePrompt } from "../src/index";

for (const format of ["toml", "yaml"] as const) {
  test(`literal extra keys survive ${format} save and reload`, async () => {
    const dir = await mkdtemp(join(tmpdir(), "textprompts-keys-"));
    try {
      const keys = ["team.name", "space key", 'quote"key', "slash\\key", "", "café", "bare_key"];
      const extras = Object.fromEntries(keys.map((key) => [key, { "nested.key": { "space key": "Support" } }]));
      const prompt = new Prompt({
        path: "input.txt",
        meta: {
          title: "Literal keys",
          extras,
          flags: { enabled: { kind: "boolean", extras } },
          variables: { name: { extras } },
        },
        prompt: "{name}{if enabled}yes{end}",
      });
      const path = join(dir, "saved.txt");
      await savePrompt(path, prompt, { format });
      const loaded = await loadPrompt(path, { metadata: "allow" });
      expect(loaded.meta.extras).toEqual(extras);
      expect(loaded.meta.flags.enabled?.extras).toEqual(extras);
      expect(loaded.meta.variables.name?.extras).toEqual(extras);
      expect(loaded.format({ name: "Ada", flags: { enabled: true } })).toBe("Adayes");
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  });
}
