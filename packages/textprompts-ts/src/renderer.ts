/**
 * AST renderer (SPEC §3.3 / §3.4).
 *
 * Walks the AST produced by `parseBody` and emits the rendered string per the
 * v2 whitespace rules. Format-time validation lives in `format-validation.ts`
 * — callers are expected to run that first; the renderer assumes inputs have
 * already been checked and only enforces enough to render coherently.
 *
 * Block form: the parser already stripped control-keyword lines from each
 * branch body, so an active branch renders by concatenating its body nodes
 * verbatim. Inactive branches contribute nothing.
 *
 * Inline form: same shape — the body nodes are substituted in place. Text
 * before the opener and after the closer (which lives on adjacent sibling
 * text nodes) is preserved without any special whitespace handling.
 */

import type { Node, SwitchNode } from "./ast";

export interface FormatInputs {
  variables: Record<string, unknown>;
  flags: Record<string, boolean | string>;
}

const renderNodes = (nodes: ReadonlyArray<Node>, inputs: FormatInputs): string => {
  let out = "";
  for (const node of nodes) {
    out += renderNode(node, inputs);
  }
  return out;
};

const objectConstructor = Function.prototype.toString.call(Object);

const isRecord = (value: object): boolean => {
  const prototype = Object.getPrototypeOf(value);
  if (prototype === null || prototype === Object.prototype) return true;
  // A JSON object can come from another realm with its own Object.prototype.
  const ctor: unknown = Object.getOwnPropertyDescriptor(prototype, "constructor")?.value;
  return (
    typeof ctor === "function" &&
    ctor.prototype === prototype &&
    Function.prototype.toString.call(ctor) === objectConstructor
  );
};

const isBuiltinMethod = (value: unknown, builtin: () => unknown): boolean =>
  value === builtin ||
  (typeof value === "function" &&
    Function.prototype.toString.call(value) === Function.prototype.toString.call(builtin));

// Inspect descriptors so choosing native coercion never evaluates a getter first.
const coercionProperty = (value: object, key: string): PropertyDescriptor | undefined => {
  let current: object | null = value;
  while (current !== null) {
    const descriptor = Object.getOwnPropertyDescriptor(current, key);
    if (descriptor !== undefined) return descriptor;
    current = Object.getPrototypeOf(current);
  }
  return undefined;
};

const stringifyValue = (value: unknown, ancestors?: Set<unknown>): string => {
  if (value === null || typeof value !== "object" || Symbol.toPrimitive in value) {
    return String(value);
  }
  if (Array.isArray(value)) {
    if (
      !isBuiltinMethod(coercionProperty(value, "toString")?.value, Array.prototype.toString) ||
      !isBuiltinMethod(coercionProperty(value, "join")?.value, Array.prototype.join)
    ) {
      return String(value);
    }
    const seen = ancestors ?? new Set<unknown>();
    // Native array stringification treats a recursive occurrence as empty.
    if (seen.has(value)) return "";
    seen.add(value);
    let rendered = "";
    const length = value.length;
    for (let index = 0; index < length; index += 1) {
      if (index > 0) rendered += ",";
      const item: unknown = value[index];
      if (item != null) rendered += stringifyValue(item, seen);
    }
    seen.delete(value);
    return rendered;
  }
  if (isRecord(value)) {
    const stringDescriptor = coercionProperty(value, "toString");
    if (
      stringDescriptor &&
      (!("value" in stringDescriptor) || typeof stringDescriptor.value === "function")
    ) {
      return String(value);
    }
    const valueDescriptor = coercionProperty(value, "valueOf");
    if (
      valueDescriptor === undefined ||
      ("value" in valueDescriptor &&
        (typeof valueDescriptor.value !== "function" ||
          isBuiltinMethod(valueDescriptor.value, Object.prototype.valueOf)))
    ) {
      return "[object Object]";
    }
  }
  return String(value);
};

const renderNode = (node: Node, inputs: FormatInputs): string => {
  switch (node.kind) {
    case "text":
      return node.value;
    case "variable": {
      return stringifyValue(inputs.variables[node.name]);
    }
    case "if": {
      const raw = inputs.flags[node.flag];
      // Defensive: treat missing as false. Validation should have caught it.
      const truthy = typeof raw === "boolean" ? raw : raw !== undefined && raw !== "";
      const active = node.negated ? !truthy : truthy;
      if (active) return renderNodes(node.body, inputs);
      if (node.elseBody !== undefined) return renderNodes(node.elseBody, inputs);
      return "";
    }
    case "switch":
      return renderSwitch(node, inputs);
  }
};

const renderSwitch = (node: SwitchNode, inputs: FormatInputs): string => {
  const raw = inputs.flags[node.flag];
  // Cases match on string value. Booleans don't make sense in switch, but
  // tolerate by coercing to string for matching purposes (the validator will
  // have raised before this point for declared flags).
  const value = typeof raw === "string" ? raw : raw === undefined ? "" : String(raw);
  for (const c of node.cases) {
    if (c.value === value) return renderNodes(c.body, inputs);
  }
  if (node.elseBody !== undefined) return renderNodes(node.elseBody, inputs);
  return "";
};

/**
 * Render an AST to a string given variable + flag inputs.
 *
 * Callers should invoke `validateInputs` first; the renderer trusts inputs
 * and does not surface friendly errors for missing flags/variables.
 */
export const render = (nodes: ReadonlyArray<Node>, inputs: FormatInputs): string => {
  return renderNodes(nodes, inputs);
};
