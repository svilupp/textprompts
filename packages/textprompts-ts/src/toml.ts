import { parse } from "smol-toml";

export const parseToml = (text: string): Record<string, unknown> => {
  return parse(text, { integersAsBigInt: "asNeeded" }) as Record<string, unknown>;
};
