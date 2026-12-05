import { defineConfig } from "tsup";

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
  external: ["@iarna/toml", "yaml"],
  dts: true,
  sourcemap: false,
  clean: true,
  target: "node18",
  splitting: false,
  esbuildOptions(options, { format }) {
    options.define = {
      ...options.define,
      __TEXTPROMPTS_NODE_ENTRY__: JSON.stringify(
        format === "esm" ? "./index.mjs" : "./index.cjs",
      ),
    };
  },
});
