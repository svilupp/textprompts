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
    const foreignArray = runInNewContext(`
      let reads = 0;
      const prototype = Object.create(Array.prototype, {
        join: {
          get() {
            const count = ++reads;
            return () => "foreign getter " + count;
          },
        },
      });
      Object.setPrototypeOf([], prototype);
    `);
    let reads = 0;
    const accessor = { toString: "data", get valueOf() {
      const count = ++reads;
      return () => "local getter " + count;
    } };
    assert.equal(
      target.format({ record: accessor, array: foreignArray }),
      "local getter 1|foreign getter 1",
    );
    assert.equal(reads, 1);
  }
}
console.log("ESM and CommonJS root and core preserve JSON records in both renderers and across realms");
