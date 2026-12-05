import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const run = (command, args, cwd) => execFileSync(command, args, { cwd, stdio: "pipe", encoding: "utf8", env: { ...process.env, TEXTPROMPTS_ESBUILD: join(root, "node_modules/.bin/esbuild") } });
const scratch = mkdtempSync(join(tmpdir(), "textprompts-package-"));
try {
  run("npm", ["run", "build"], root);
  const [packed] = JSON.parse(run("npm", ["pack", "--json", "--pack-destination", scratch], root));
  const consumer = join(scratch, "consumer");
  mkdirSync(consumer);
  writeFileSync(join(consumer, "package.json"), JSON.stringify({ private: true, type: "module" }));
  run("npm", ["install", "--ignore-scripts", "--no-audit", "--no-fund", join(scratch, packed.filename)], consumer);
  const cases = process.argv.slice(2);
  const files = cases.length ? cases : readdirSync(join(root, "tests/package")).filter((file) => file.endsWith(".mjs"));
  for (const file of files) {
    copyFileSync(join(root, "tests/package", file), join(consumer, file));
    process.stdout.write(run("node", [file], consumer));
  }
} catch (error) {
  if (error.stdout) process.stdout.write(error.stdout);
  if (error.stderr) process.stderr.write(error.stderr);
  throw error;
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
