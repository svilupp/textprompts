import { expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

test("JSON output honors configured metadata and explicit overrides", () => {
  const dir = mkdtempSync(join(tmpdir(), "textprompts-cli-"));
  const file = join(dir, "catalog.txt");
  const cli = join(import.meta.dir, "../src/cli.ts");
  const run = (...args: string[]) => Bun.spawnSync([process.execPath, cli, ...args, file], {
    env: { ...process.env, TEXTPROMPTS_METADATA_MODE: "strict" },
  });
  try {
    writeFileSync(file, '---\ntitle = "Actual title"\nversion = "1"\ndescription = "Example"\n---\nBody');
    expect(JSON.parse(run("--json").stdout.toString()).title).toBe("Actual title");
    expect(JSON.parse(run("--json", "--metadata", "ignore").stdout.toString()).title).toBe("catalog");
    writeFileSync(file, "Body");
    expect(run("--json").exitCode).toBe(1);
    expect(run().stdout.toString().trim()).toBe("Body");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
