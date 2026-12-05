import YAML from "yaml";

export const parseYaml = (text: string): Record<string, unknown> => {
  const result = YAML.parse(text, { intAsBigInt: true });
  if (result == null) {
    return {};
  }
  if (typeof result !== "object" || Array.isArray(result)) {
    // Throw generic Error (not InvalidMetadataError) so parser falls through
    // to report the TOML error - user likely was trying TOML syntax
    throw new Error(`Front matter must be a mapping, got ${typeof result}`);
  }
  return normalizeYamlValues(result as Record<string, unknown>);
};

/** Keep safe integers as numbers and preserve larger integers exactly, at every depth. */
const normalizeYamlValue = (value: unknown): unknown => {
  if (typeof value === "bigint") {
    return value >= BigInt(Number.MIN_SAFE_INTEGER) && value <= BigInt(Number.MAX_SAFE_INTEGER)
      ? Number(value)
      : value;
  }
  if (value instanceof Date) return value.toISOString().split("T")[0];
  if (Array.isArray(value)) return value.map(normalizeYamlValue);
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, nested]) => [key, normalizeYamlValue(nested)]),
    );
  }
  return value;
};

const normalizeYamlValues = (data: Record<string, unknown>): Record<string, unknown> =>
  normalizeYamlValue(data) as Record<string, unknown>;
