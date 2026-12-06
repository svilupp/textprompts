// One package version shares constructors and process defaults across ESM/CJS.
// Symbols also work in browser realms without introducing any Node imports.
declare const __TEXTPROMPTS_PACKAGE_VERSION__: string | undefined;
const version =
  typeof __TEXTPROMPTS_PACKAGE_VERSION__ === "string" ? __TEXTPROMPTS_PACKAGE_VERSION__ : "source";
const key = Symbol.for(`textprompts.runtime.${version}`);
const globals = globalThis as typeof globalThis & {
  [key: symbol]: Map<string, unknown> | undefined;
};
if (!globals[key]) globals[key] = new Map<string, unknown>();
const runtime = globals[key];

export const shareRuntime = <T>(name: string, create: () => T): T => {
  if (!runtime.has(name)) runtime.set(name, create());
  return runtime.get(name) as T;
};
