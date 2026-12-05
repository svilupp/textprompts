import { readFile } from "node:fs/promises";
import {
  FormatError,
  type Prompt,
  TextPromptsError,
  loadPrompt,
  savePrompt,
} from "../../../textprompts-ts/src/index";

type Request = {
  path: string;
  save: string | null;
  format: "toml" | "yaml";
  inputs: Record<string, unknown>[];
  edit_tier: boolean;
};

const observe = (prompt: Prompt, inputs: Request["inputs"]) => {
  const meta = prompt.meta;
  const outcomes = inputs.map((values) => {
    try {
      return ["ok", prompt.format(values)];
    } catch (error) {
      if (error instanceof FormatError) return ["error", "format", error.code];
      throw error;
    }
  });
  return {
    body: prompt.toString(),
    meta: {
      title: meta.title ?? null,
      version: meta.version ?? null,
      description: meta.description ?? null,
      author: meta.author ?? null,
      created: meta.created ?? null,
      extras: meta.extras,
      flags: Object.fromEntries(
        Object.entries(meta.flags).map(([name, flag]) => [
          name,
          {
            kind: flag.kind,
            values: flag.kind === "enum" ? flag.values : null,
            description: flag.description ?? null,
            extras: flag.extras,
          },
        ]),
      ),
      variables: Object.fromEntries(
        Object.entries(meta.variables).map(([name, variable]) => [
          name,
          { description: variable.description ?? null, extras: variable.extras },
        ]),
      ),
    },
    outcomes,
  };
};

const requests: Request[] = JSON.parse(await readFile(process.argv[2]!, "utf8"));
const observations = [];
for (const request of requests) {
  const prompt = await loadPrompt(request.path, { metadata: "allow" });
  if (request.edit_tier) {
    prompt.meta.flags.tier!.description = "Edited plan";
    prompt.meta.flags.tier!.extras.review = "explicitly authored";
  }
  const before = observe(prompt, request.inputs);
  let saved = null;
  let reopened = null;
  if (request.save) {
    try {
      await savePrompt(request.save, prompt, { format: request.format });
      saved = { ok: true };
      if (request.edit_tier) {
        reopened = observe(await loadPrompt(request.save, { metadata: "allow" }), request.inputs);
      }
    } catch (error) {
      if (!(error instanceof TextPromptsError)) throw error;
      saved = { ok: false, name: error.name, message: error.message };
    }
  }
  observations.push({ view: before, save: saved, reopened });
}
process.stdout.write(JSON.stringify(observations));
