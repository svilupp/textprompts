import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { FormatError } from "../src/errors";
import { Prompt } from "../src/models";
import { savePrompt } from "../src/savers";

const outcome = (prompt: Prompt, tier: string): string => {
  try { return prompt.format({ flags: { tier } }); }
  catch (error) { if (error instanceof FormatError) return error.code; throw error; }
};

test("all 16 modeled round trips retain enum outcomes and authored schema", async () => {
  const directory = await mkdtemp(join(tmpdir(), "authored-flags-"));
  try {
    for (const authored of [false, true]) for (const fallback of [false, true]) for (const value of ["free", "trial"]) for (const format of ["toml", "yaml"] as const) {
      const header = authored ? '---\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\ndescription = "Plan"\ncustom = "kept"\n[variables.person]\ndescription = "Name"\n---\n' : "";
      const body = `{switch tier}{case free}case${fallback ? "{else}fallback" : ""}{end}`;
      const prompt = Prompt.fromString(header + body);
      const before = outcome(prompt, value);
      const path = join(directory, "saved.txt");
      await savePrompt(path, prompt, { format });
      const reloaded = await Prompt.fromPath(path);
      expect(outcome(reloaded, value)).toBe(before);
      expect(Object.hasOwn(reloaded.prompt.meta.flags, "tier")).toBe(authored);
      expect(Object.hasOwn(prompt.meta.flags, "tier")).toBe(true);
      expect(Object.hasOwn(reloaded.meta.flags, "tier")).toBe(true);
      if (authored) {
        expect(reloaded.meta.flags.tier).toEqual(prompt.meta.flags.tier);
        expect(reloaded.meta.variables).toEqual(prompt.meta.variables);
      }
    }
    for (const format of ["toml", "yaml"] as const) {
      const path = join(directory, "saved.txt");
      const manual = new Prompt({path: "manual", meta: {flags: { tier: { kind: "enum", values: ["free"], extras: {} } }}, prompt: "{switch tier}{case free}case{else}fallback{end}"});
      await savePrompt(path, manual, {format});
      expect(outcome(await Prompt.fromPath(path), "trial")).toBe("E_INVALID_FLAG_VALUE");
      await savePrompt(path, Prompt.fromString("{if enabled}YES{end}"), {format});
      const reloaded = await Prompt.fromPath(path);
      expect(reloaded.format({flags: {enabled: true}})).toBe("YES");
      expect(Object.hasOwn(reloaded.meta.flags, "enabled")).toBe(true);
      expect(Object.keys(reloaded.prompt.meta.flags)).toEqual([]);
    }
  } finally { await rm(directory, { recursive: true, force: true }); }
});
