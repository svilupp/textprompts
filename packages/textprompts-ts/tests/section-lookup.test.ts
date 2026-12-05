import { expect, test } from "bun:test";
import { getSectionText } from "../src/sections";

test("normalized anchor lookup skips unregistered preamble IDs", () => {
  const doc = "Intro text\n# Section\nCorrect body";
  for (const query of ["section", "Section", " SECTION! "]) {
    expect(getSectionText(doc, query)).toBe("Correct body");
  }
  expect(getSectionText("Intro text\n# Other\nBody", "Section")).toBeNull();
  expect(getSectionText("Intro text", "Section")).toBeNull();
  for (const query of ["constructor", "toString", "__proto__"]) {
    expect(getSectionText(doc, query)).toBeNull();
  }
});
