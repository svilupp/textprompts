import type { PromptMeta } from "./models";

/** Serialize metadata with exact JSON integer tokens, including bigint extras. */
export const stringifyMetadata = (meta: PromptMeta): string => {
  const ancestors = new Set<object>();
  const serialize = (value: unknown, depth: number): string | undefined => {
    if (typeof value === "bigint") return String(value);
    if (value === null || typeof value !== "object" || value instanceof Date) {
      return JSON.stringify(value);
    }
    if (ancestors.has(value)) throw new TypeError("Cannot serialize cyclic metadata");
    ancestors.add(value);
    try {
      const indent = "  ".repeat(depth + 1);
      const closeIndent = "  ".repeat(depth);
      if (Array.isArray(value)) {
        const items = Array.from(value, (item) => serialize(item, depth + 1) ?? "null");
        return items.length ? `[\n${indent}${items.join(`,\n${indent}`)}\n${closeIndent}]` : "[]";
      }
      const items: string[] = [];
      for (const [key, nested] of Object.entries(value)) {
        const encoded = serialize(nested, depth + 1);
        if (encoded !== undefined) items.push(`${JSON.stringify(key)}: ${encoded}`);
      }
      return items.length ? `{\n${indent}${items.join(`,\n${indent}`)}\n${closeIndent}}` : "{}";
    } finally {
      ancestors.delete(value);
    }
  };
  return serialize(meta, 0) as string;
};
