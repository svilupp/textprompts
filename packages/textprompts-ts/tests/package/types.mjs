import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

for (const ext of ["mts", "cts"]) {
  const file = `consumer.${ext}`;
  writeFileSync(file, `
import { Prompt, loadPrompt } from "textprompts";
import { Prompt as Core, setMetadata } from "textprompts/core";
const prompt: Core = Prompt.fromString("Hello {name}");
const loaded: Promise<Prompt> = loadPrompt("prompt.txt");
setMetadata("allow");
prompt.format({ name: "Ada" });
void loaded;
`);
  execFileSync(join(dirname(process.env.TEXTPROMPTS_ESBUILD), "tsc"), ["--skipLibCheck", "--noEmit", "--target", "es2022", "--module", "node16", "--moduleResolution", "node16", file], { stdio: "pipe" });
  console.log(`${ext}: installed root/core static imports compile under Node16 resolution`);
}
