import assert from "node:assert/strict";
import { createRequire } from "node:module";
import * as esm from "textprompts";

const require = createRequire(import.meta.url);
const shapes = [["free"], ["pro"], ["free", "pro"]].flatMap((cases) =>
  [false, true].map((fallback) => ({ cases, fallback })),
);
const body = ({ cases, fallback }) => "{switch tier}" + cases.map((v) => `{case ${v}}${v}`).join("") + (fallback ? "{else}OTHER" : "") + "{end}";
let checks = 0;
for (const api of [esm, require("textprompts")]) {
  for (const left of shapes) for (const right of shapes) for (const tier of ["free", "pro", "trial"]) {
    const prompt = api.Prompt.fromString(`${body(left)}|${body(right)}`);
    const acceptable = [left, right].every(({ cases, fallback }) => cases.includes(tier) || fallback);
    for (const target of [prompt, prompt.prompt]) {
      if (acceptable) assert.equal(target.format({ flags: { tier } }), [left, right].map(({ cases }) => cases.includes(tier) ? tier : "OTHER").join("|"));
      else assert.throws(() => target.format({ flags: { tier } }), { code: "E_INVALID_FLAG_VALUE" });
      checks++;
    }
  }
}
console.log(`Installed ESM/CJS per-occurrence switch validation: ${checks} assertions passed`);
