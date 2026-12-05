import { expect, test } from "bun:test";
import { getSectionText } from "../src/sections";

test("an anchored sibling owns its anchor and excludes its heading from its body", () => {
  for (const anchor of ['<a id="two"></a>', '<!-- @id:two -->']) {
    const doc = `# One\nfirst\n${anchor}\n# Two\nsecond`;
    expect(getSectionText(doc, "one")).toBe("first");
    expect(getSectionText(doc, "two")).toBe("second");
  }
});
