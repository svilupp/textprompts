import { readFileSync } from "node:fs";
import { defineConfig } from "tsup";

const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

export default defineConfig({
  entry: {
    index: "src/index.ts",
    core: "src/core.ts",
    cli: "src/cli.ts",
  },
  format: ["esm", "cjs"],
  outExtension({ format }) {
    return { js: format === "esm" ? ".mjs" : ".cjs" };
  },
  external: ["smol-toml", "yaml"],
  dts: true,
  sourcemap: false,
  clean: true,
  target: "node18",
  splitting: true,
  esbuildOptions(options) {
    options.define = {
      ...options.define,
      __TEXTPROMPTS_PACKAGE_VERSION__: JSON.stringify(version),
      __TEXTPROMPTS_NODE_ENTRY__: JSON.stringify("textprompts"),
    };
  },
});
