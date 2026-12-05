import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Prompt } from "../src/models";
import { savePrompt } from "../src/savers";

const body = "{switch tier}{case free}FREE{else}OTHER{end}{if enabled}YES{end}";

test("new, replaced and mutated flag declarations survive save/reload", async () => {
  const directory = await mkdtemp(join(tmpdir(), "edited-flags-"));
  const path = join(directory, "saved.txt");
  try {
    for (const format of ["toml", "yaml"] as const) for (const edit of ["replace", "values", "description", "extras"]) {
      const prompt = Prompt.fromString(body);
      prompt.meta.flags.new_flag = {kind: "boolean", description: "Added", extras: {}};
      const tier = prompt.meta.flags.tier;
      if (edit === "replace") prompt.meta.flags.tier = {kind: "enum", values: ["free", "trial"], description: "Replaced", extras: {}};
      else if (tier?.kind === "enum") {
        if (edit === "values") tier.values.push("trial");
        else if (edit === "description") tier.description = "Edited";
        else tier.extras.owner = "Edited";
      }
      await savePrompt(path, prompt, {format});
      const reloaded = await Prompt.fromPath(path);
      expect(Object.keys(reloaded.prompt.meta.flags).sort()).toEqual(["new_flag", "tier"]);
      expect(reloaded.meta.flags.tier).toEqual(prompt.meta.flags.tier);
      expect(reloaded.meta.flags.new_flag).toEqual(prompt.meta.flags.new_flag);
      expect(Object.hasOwn(reloaded.meta.flags, "enabled")).toBe(true);
      expect(reloaded.format({flags: {tier: "free", enabled: true}})).toBe("FREEYES");
      expect(() => reloaded.format({flags: {tier: "other", enabled: true}})).toThrow(expect.objectContaining({code: "E_INVALID_FLAG_VALUE"}));
      expect(Object.keys(JSON.parse(JSON.stringify(prompt.meta.flags.tier))).every((key) => ["kind", "values", "description", "extras"].includes(key))).toBe(true);
    }
    for (const format of ["toml", "yaml"] as const) {
      const prompt = Prompt.fromString('---\n[flags.unused]\ntype = "boolean"\n---\n'+body);
      delete prompt.meta.flags.unused;
      await savePrompt(path, prompt, {format});
      const reloaded = await Prompt.fromPath(path);
      expect(Object.keys(reloaded.prompt.meta.flags)).toEqual([]);
      expect(reloaded.format({flags: {tier: "trial", enabled: true}})).toBe("OTHERYES");
    }
  } finally { await rm(directory, {recursive: true, force: true}); }
});

test("inference origin belongs to a prompt, name and original record", async () => {
  const directory = await mkdtemp(join(tmpdir(), "scoped-flag-origin-"));
  const path = join(directory, "saved.txt");
  try {
    for (const format of ["toml", "yaml"] as const) for (const action of ["alias", "rename", "transfer", "replace_other_inferred"]) {
      const source = Prompt.fromString("{if original}YES{end}");
      const declaration = source.meta.flags.original;
      if (declaration === undefined) throw new Error("Missing inferred record");
      let target: Prompt;
      let authoredName: string;
      if (action === "alias" || action === "rename") {
        target = source;
        target.meta.flags.new_name = declaration;
        if (action === "rename") delete target.meta.flags.original;
        authoredName = "new_name";
      } else if (action === "transfer") {
        target = Prompt.fromString("Body");
        target.meta.flags.original = declaration;
        authoredName = "original";
      } else {
        target = Prompt.fromString("{if original}TARGET{end}");
        target.meta.flags.original = declaration;
        authoredName = "original";
      }
      await savePrompt(path, target, {format});
      const reloaded = await Prompt.fromPath(path);
      expect(Object.keys(reloaded.prompt.meta.flags)).toEqual([authoredName]);
      expect(reloaded.meta.flags[authoredName]).toEqual(declaration);
    }
  } finally { await rm(directory, {recursive: true, force: true}); }
});
