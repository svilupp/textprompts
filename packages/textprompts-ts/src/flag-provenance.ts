/** Private provenance for inferred introspection records; never serialized. */
import type { FlagDecl } from "./frontmatter-schema";

const inferredFlags = new WeakMap<FlagDecl, { kind: FlagDecl["kind"]; values?: string[] }>();

export const markInferredFlag = (decl: FlagDecl): FlagDecl => {
  inferredFlags.set(decl, {
    kind: decl.kind,
    ...(decl.kind === "enum" ? { values: [...decl.values] } : {}),
  });
  return decl;
};

/** Replacing or observably editing an inferred record makes it authored. */
export const isAuthoredFlag = (decl: FlagDecl): boolean => {
  const initial = inferredFlags.get(decl);
  if (
    initial === undefined ||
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
