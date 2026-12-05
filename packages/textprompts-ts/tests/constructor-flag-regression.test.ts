import { expect, test } from "bun:test";
import { Prompt } from "../src/models";

test("prototype property names are ordinary flag identifiers", () => {
  for (const name of ["constructor", "toString", "hasOwnProperty", "builder"]) {
    const body = `{if ${name}}YES{else}NO{end}`;
    const implicit = Prompt.fromString(body);
    expect(Object.hasOwn(implicit.meta.flags, name)).toBe(true);
    expect(implicit.format({ flags: { [name]: true } })).toBe("YES");
    expect(implicit.format({ flags: { [name]: false } })).toBe("NO");
    expect(() => implicit.format({ flags: { [name]: "true" } })).toThrow(expect.objectContaining({ code: "E_WRONG_FLAG_TYPE" }));
    const explicit = Prompt.fromString(`---\nflags:\n  ${name}:\n    type: boolean\n---\n${body}`);
    expect(explicit.format({ flags: { [name]: true } })).toBe("YES");
    const enumPrompt = Prompt.fromString(`{switch ${name}}{case free}FREE{else}OTHER{end}`);
    expect(enumPrompt.format({ flags: { [name]: "trial" } })).toBe("OTHER");
    expect(Object.hasOwn(enumPrompt.meta.flags, name)).toBe(true);
  }
});
