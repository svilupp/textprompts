import { expect, test } from "bun:test";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Prompt } from "../src/models";
import { savePrompt } from "../src/savers";

const body = "{switch tier}{case free}FREE{else}OTHER{end}";
const header = '---\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\n---\n';

const outcome = (render: () => string) => {
  try {
    return render();
  } catch (error) {
    return (error as { code: string }).code;
  }
};

test("live declarations agree across both renderers and TOML/YAML reloads", async () => {
  const directory = await mkdtemp(join(tmpdir(), "live-flags-"));
  const path = join(directory, "saved.txt");
  try {
    for (const authored of [false, true]) {
      for (const edit of ["unchanged", "describe", "delete"]) {
        for (const format of ["toml", "yaml"] as const) {
          const prompt = Prompt.fromString((authored ? header : "") + body);
          if (edit === "describe") {
            const tier = prompt.meta.flags.tier;
            if (tier) tier.description = "Plan";
          } else if (edit === "delete") delete prompt.meta.flags.tier;
          const declared = edit === "describe" || (authored && edit !== "delete");
          const expected = ["FREE", declared ? "E_INVALID_FLAG_VALUE" : "OTHER"];
          const outputs = (p: Prompt) =>
            [p.format.bind(p), p.prompt.format.bind(p.prompt)].map((render) =>
              ["free", "trial"].map((tier) => outcome(() => render({ flags: { tier } }))),
            );
          expect(outputs(prompt)).toEqual([expected, expected]);
          await savePrompt(path, prompt, { format });
          expect(outputs(await Prompt.fromPath(path))).toEqual([expected, expected]);
          expect((await readFile(path, "utf8")).includes("flags")).toBe(declared);
        }
      }
    }
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
