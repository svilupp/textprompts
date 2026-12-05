import { expect, test } from "bun:test";
import { MissingMetadataError } from "../src/errors";
import { Prompt } from "../src/models";

test("only an exact first-line delimiter opens frontmatter", () => {
  for (const opening of ["----", "---suffix", "--- ", "---\t"]) {
    const content = `${opening}\nBody`;
    expect(Prompt.fromString(content).format()).toBe(content);
  }
  expect(Prompt.fromString('---\ntitle = "Example"\n---\nBody').format()).toBe("Body");
  expect(() => Prompt.fromString("---\nBody")).toThrow();
  expect(() => Prompt.fromString("---")).toThrow();
  expect(() => Prompt.fromString("----\nBody", { metadata: "strict" })).toThrow(
    MissingMetadataError,
  );
});
