import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import * as esm from "textprompts";

const require = createRequire(import.meta.url);
const body = "{switch tier}{case free}FREE{else}OTHER{end}";
const header = '---\n[flags.tier]\ntype="enum"\nvalues=["free"]\n---\n';
const directory = await mkdtemp(join(tmpdir(), "live-authored-"));
let checks = 0;
try {
  for (const api of [esm, require("textprompts")]) {
    for (const authored of [false, true]) {
      for (const edit of ["unchanged", "describe", "delete"]) {
        for (const format of ["toml", "yaml"]) {
          const p = api.Prompt.fromString((authored ? header : "") + body);
          if (edit === "describe") p.meta.flags.tier.description = "Plan";
          if (edit === "delete") delete p.meta.flags.tier;
          const declared = edit === "describe" || (authored && edit !== "delete");
          const verify = (prompt) => {
            for (const target of [prompt, prompt.prompt]) {
              assert.equal(target.format({ flags: { tier: "free" } }), "FREE");
              if (declared) assert.throws(() => target.format({ flags: { tier: "trial" } }), { code: "E_INVALID_FLAG_VALUE" });
              else assert.equal(target.format({ flags: { tier: "trial" } }), "OTHER");
              checks += 2;
            }
          };
          verify(p);
          const path = join(directory, "saved.txt");
          await api.savePrompt(path, p, { format });
          verify(await api.Prompt.fromPath(path));
        }
      }
    }
  }
  console.log(`Installed ESM/CJS live authored declarations: ${checks} assertions passed`);
} finally {
  await rm(directory, { recursive: true, force: true });
}
