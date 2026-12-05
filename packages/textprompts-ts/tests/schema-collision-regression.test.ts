import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

test("declarations and body references share flag and variable namespaces", () => {
  const standard = 'title = "Example"\ndescription = "Example"\nversion = "1"\n';
  const cases = [
    ['[flags.name]\ntype = "boolean"\ndescription = "Name"', "{name}"],
    ['[variables.name]\ndescription = "Name"', "{if name}YES{end}"],
    ['[variables.name]\ndescription = "Name"', "{switch name}{case yes}YES{end}"],
  ];
  for (const metadata of ["allow", "strict"]) {
    for (const [declaration, body] of cases) {
      expect(() => Prompt.fromString(`---\n${standard}${declaration}\n---\n${body}`, { metadata })).toThrow(
        expect.objectContaining({ code: "E_FLAG_AND_VARIABLE_COLLISION" }),
      );
    }
  }
  expect(Prompt.fromString('---\n[variables.name]\n---\n{name}').format({ name: "Ada" })).toBe("Ada");
  expect(Prompt.fromString('---\n[flags.name]\ntype = "boolean"\n---\n{if name}YES{end}').format({ flags: { name: true } })).toBe("YES");
});
