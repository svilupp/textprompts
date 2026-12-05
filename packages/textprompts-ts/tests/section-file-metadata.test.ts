import { expect, test } from "bun:test";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { MissingMetadataError } from "../src/errors";
import { loadPrompt, loadSection } from "../src/loaders";

const headers = {
  toml: 'title = "Outer"\ndescription = "Document"\nversion = "1"\n[flags.tier]\ntype = "enum"\nvalues = ["free"]\ndescription = "Plan"',
  yaml: 'title: Outer\ndescription: Document\nversion: "1"\nflags:\n  tier:\n    type: enum\n    values: [free]\n    description: Plan',
};

test("section loads use outer metadata and reconcile only the selected body", async () => {
  const directory = await mkdtemp(join(tmpdir(), "section-meta-"));
  const path = join(directory, "source.txt");
  try {
    for (const frontmatterFormat of ["toml", "yaml"] as const) {
      await writeFile(path, `---\n${headers[frontmatterFormat]}\n---\n# Heading {heading_var}\n<note id="chosen">\nHello {name}: {switch tier}{case free}FREE{else}OTHER{end}\n</note>\n<note id="other">Broken {if never}</note>`);
      await expect(loadPrompt(path)).rejects.toThrow();
      for (const metadata of ["allow", "strict"]) {
        const prompt = await loadSection(path, "chosen", { metadata, frontmatterFormat });
        expect(prompt.meta.title).toBe("Outer");
        expect(prompt.format({name: "Ada", flags: {tier: "free"}})).toBe("Hello Ada: FREE");
        expect(() => prompt.format({name: "Ada", flags: {tier: "trial"}})).toThrow(expect.objectContaining({code: "E_INVALID_FLAG_VALUE"}));
      }
      const ignored = await loadSection(path, "chosen", {metadata: "ignore"});
      expect(ignored.meta.title).toBe("source");
      expect(ignored.format({name: "Ada", flags: {tier: "trial"}})).toBe("Hello Ada: OTHER");
    }
    const literal = '---\ntitle = "Inner"\ndescription = "Inner"\nversion = "1"\n---\nHello {name}';
    await writeFile(path, `<note id="literal">\n${literal}\n</note>`);
    await expect(loadSection(path, "literal", {metadata: "strict"})).rejects.toBeInstanceOf(MissingMetadataError);
    for (const metadata of ["allow", "ignore"]) {
      const prompt = await loadSection(path, "literal", {metadata});
      expect(prompt.meta.title).toBe("source");
      expect(prompt.format({name: "Ada"})).toBe(literal.replace("{name}", "Ada"));
    }
    await writeFile(path, `---\n${headers.toml}\n---\n<note id="literal">\n${literal}\n</note>`);
    const literalWithOuter = await loadSection(path, "literal", {metadata: "strict"});
    expect(literalWithOuter.meta.title).toBe("Outer");
    expect(literalWithOuter.format({name: "Ada"})).toBe(literal.replace("{name}", "Ada"));
  } finally { await rm(directory, {recursive: true, force: true}); }
});
