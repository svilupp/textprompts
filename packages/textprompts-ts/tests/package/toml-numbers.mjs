import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);

const cases = [
  ["positive", "+42", 42], ["negative", "-42", -42],
  ["safe", "9007199254740991", 9007199254740991],
  ["bigint", "9007199254740993", 9007199254740993n],
  ["min", "-9223372036854775808", -9223372036854775808n],
  ["max", "9223372036854775807", 9223372036854775807n],
  ["integral", "9007199254740992.0", 9007199254740992],
  ["negativeIntegral", "-9007199254740992.0", -9007199254740992],
  ["belowExponent", "1e20", 1e20], ["exponent", "1e30", 1e30],
  ["tiny", "5e-324", Number.MIN_VALUE], ["largest", "1.7976931348623157e308", Number.MAX_VALUE],
  ["infinity", "+inf", Infinity], ["negativeInfinity", "-inf", -Infinity],
  ["nan", "nan", NaN], ["negativeZero", "-0.0", -0],
];
for (const [format, api] of [["ESM", await import("textprompts")], ["CJS", require("textprompts")]]) {
  for (const [name, literal, value] of cases) {
    const prompt = api.Prompt.fromString(`---\nv = ${literal}\nvalues = [${literal}, ${literal}]\n---\nBody`, { frontmatterFormat: "toml" });
    assert.ok(Object.is(prompt.meta.extras.v, value), `${name}: initial representation`);
    await api.savePrompt("number.txt", prompt);
    const reloaded = await api.loadPrompt("number.txt", { frontmatterFormat: "toml" });
    assert.equal(typeof reloaded.meta.extras.v, typeof value, name);
    assert.ok(Object.is(reloaded.meta.extras.v, value), name);
    assert.ok(reloaded.meta.extras.values.every((v) => Object.is(v, value)), `${name}: array`);
    if (name === "integral") assert.match(readFileSync("number.txt", "utf8"), /v = 9007199254740992\.0/);
  }
  console.log(`${format}: ${cases.length} TOML scalar and array numeric cases preserve values and runtime types`);
}
