import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { runInNewContext } from "node:vm";
import { Prompt as EsmPrompt } from "textprompts";
import { Prompt as EsmCorePrompt } from "textprompts/core";

const require = createRequire(import.meta.url);
const { Prompt: CjsPrompt } = require("textprompts");
const { Prompt: CjsCorePrompt } = require("textprompts/core");

const foreignRecord = runInNewContext('JSON.parse(\'{"toString":"data"}\')');
const localRecord = JSON.parse('{"toString":0,"valueOf":null}');
const promptBody = "{record}|{array}";
const array = Object.assign([null, [localRecord], []], { map: "ordinary data" });
const hookedArray = Object.assign([1, 2], { join: () => "array hook" });
for (const Prompt of [EsmPrompt, EsmCorePrompt, CjsPrompt, CjsCorePrompt]) {
  const prompt = Prompt.fromString(promptBody);
  for (const target of [prompt, prompt.prompt]) {
    assert.equal(
      target.format({ record: foreignRecord, array }),
      "[object Object]|,[object Object],",
    );
    assert.equal(
      target.format({ record: { toString: () => "object hook" }, array: hookedArray }),
      "object hook|array hook",
    );
  }
}
console.log("ESM and CommonJS root and core preserve JSON records in both renderers and across realms");
