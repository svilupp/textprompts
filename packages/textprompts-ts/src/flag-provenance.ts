import { shareRuntime } from "./shared-runtime";
/** Private per-prompt inference provenance; never serialized as metadata. */
import type { FlagDecl } from "./frontmatter-schema";
import type { Prompt, PromptMeta } from "./models";

type InferredFlag = {
  record: FlagDecl;
  kind: FlagDecl["kind"];
  values?: string[];
};

const inferredFlags = shareRuntime(
  "inferredFlags",
  () => new WeakMap<Prompt, Map<string, InferredFlag>>(),
);

export const recordInferredFlags = (
  prompt: Prompt,
  declaredFlags: Record<string, FlagDecl>,
): Prompt => {
  const inferred = new Map<string, InferredFlag>();
  for (const [name, decl] of Object.entries(prompt.meta.flags)) {
    if (!Object.hasOwn(declaredFlags, name)) {
      inferred.set(name, {
        record: decl,
        kind: decl.kind,
        ...(decl.kind === "enum" ? { values: [...decl.values] } : {}),
      });
    }
  }
  inferredFlags.set(prompt, inferred);
  prompt.prompt.bindValidationMeta(() => effectiveMeta(prompt));
  return prompt;
};

/** New names, transferred/replaced records and observable edits are authored. */
export const isAuthoredFlag = (prompt: Prompt, name: string, decl: FlagDecl): boolean => {
  const initial = inferredFlags.get(prompt)?.get(name);
  if (
    initial === undefined ||
    decl !== initial.record ||
    decl.kind !== initial.kind ||
    decl.description !== undefined ||
    Object.keys(decl.extras).length > 0
  )
    return true;
  if (decl.kind === "enum") {
    const values = initial.values ?? [];
    return (
      decl.values.length !== values.length || decl.values.some((value, i) => value !== values[i])
    );
  }
  return false;
};

/** Rendering and saving share the current authored declarations. */
export const effectiveMeta = (prompt: Prompt): PromptMeta => ({
  ...prompt.meta,
  flags: Object.fromEntries(
    Object.entries(prompt.meta.flags).filter(([name, decl]) => isAuthoredFlag(prompt, name, decl)),
  ),
});
