# File Format

<!-- {% raw %} -->

TextPrompts uses a simple file format with optional TOML or YAML frontmatter delimited by `---`.

Both TOML and YAML are supported automatically — the parser tries TOML first and falls back to YAML if TOML parsing fails. This means existing TOML files continue to work without changes.

## Basic Structure

### TOML (original format)

```
---
title = "Product support"
version = "1.0.0"
author = "Support team"
created = "2024-01-15"
description = "Respond to product questions"
---
Your prompt content goes here.
You can use {variables} for string formatting.
```

### YAML (also supported)

```
---
title: Product support
version: "1.0.0"
author: Support team
created: 2024-01-15
description: Respond to product questions
---
Your prompt content goes here.
You can use {variables} for string formatting.
```

## Metadata Fields

The metadata mode determines which fields a prompt must supply.

| Mode | Header requirements |
| --- | --- |
| `allow` (default) | The header and all its fields are optional. File loading uses the filename stem as a fallback title. |
| `strict` | Supply a header with nonempty `title`, `version` and `description` fields. |
| `ignore` | The loader treats the entire file, including delimiters, as prompt text. |

Use `author` for the author’s name and `created` for an ISO date such as `2024-01-15`. Both fields are optional. A version is a string label. Semantic versions such as `1.0.0` are a convention.

## Examples

### Full Metadata Example

```
---
title = "Customer Support Response"
version = "1.2.0"
author = "Support Team"
created = "2024-01-15"
description = "Standard response template for customer inquiries"
---
Dear {customer_name},

Thank you for contacting {company_name} regarding {issue_type}.

We have received your request and will respond within {response_time}.

Best regards,
{agent_name}
{company_name} Support Team
```

### Full Metadata Example (YAML)

```
---
title: Customer Support Response
version: "1.2.0"
author: Support Team
created: 2024-01-15
description: Standard response template for customer inquiries
---
Dear {customer_name},

Thank you for contacting {company_name} regarding {issue_type}.

We have received your request and will respond within {response_time}.

Best regards,
{agent_name}
{company_name} Support Team
```

### Minimal Example

```
---
title = "Simple Greeting"
---
Hello {name}!
```

### No Metadata Example

```
This is a simple prompt without any metadata.
Just use {variables} as needed.
```

To load prompts without metadata:
```python
from textprompts import load_prompt

prompt = load_prompt("simple.txt", metadata="ignore")
```

## Format Rules

### Frontmatter Delimiters

- Must use exactly three dashes: `---`
- Must be on their own lines
- First delimiter must be at the start of the file
- Second delimiter marks the end of metadata

### TOML Syntax

The frontmatter can use standard TOML syntax:
- Strings must be quoted: `title = "My Prompt"`
- Dates use ISO format: `created = "2024-01-15"`
- Comments allowed: `# This is a comment`

### YAML Syntax

Alternatively, you can use YAML syntax:
- Strings can be unquoted: `title: My Prompt`
- Dates are auto-parsed: `created: 2024-01-15`
- Comments allowed: `# This is a comment`
- Quote strings with special characters: `description: "Has: colons"`

Custom metadata is available in `prompt.meta.extras`. Nested mappings and lists keep their structure, including boolean and numeric values. Quote strings such as version labels when their spelling matters.

```yaml
version: "1.0"
settings:
  tone: warm
  retries: 2
```

### Format Detection

The parser uses a **try TOML first, fallback to YAML** strategy:
1. If the front matter is valid TOML, it is parsed as TOML
2. If TOML parsing fails, YAML parsing is attempted
3. If both fail, the TOML error is reported (for backward compatibility)

### Content Body

- Everything after the second `---` is the prompt content
- The loader normalizes line endings to LF and removes common leading indentation.
- When a blank separator line follows the closing delimiter, the loader consumes that line. Other body line breaks and trailing whitespace on nonblank lines are preserved.
- Use `{variable}` for string formatting placeholders
- Use `{{` and `}}` to write literal braces — `{{name}}` renders as the literal text `{name}` (matches Python's `str.format`)

## Special Cases

### Triple Dashes in Content

If your prompt content contains `---`, it won't interfere with parsing:

```
---
title = "Code Example"
---

Here's a YAML frontmatter example:
---
title: "My Document"
---
This works fine!
```

### Empty Content

Prompts with empty content will raise a validation error:

```
---
title = "Empty Prompt"
---
```

Loading this file raises `ParseError` with code `E_EMPTY_PROMPT`.

### Saving with Format Choice

You can choose the output format when saving prompts:

```python
from textprompts import save_prompt

# Save with TOML front matter (default)
save_prompt("prompt.txt", "Hello {name}")

# Save with YAML front matter
save_prompt("prompt.txt", "Hello {name}", format="yaml")
```

```typescript
import { savePrompt } from "textprompts";

// Save with TOML (default)
await savePrompt("prompt.txt", "Hello {name}");

// Save with YAML
await savePrompt("prompt.txt", "Hello {name}", { format: "yaml" });
```

### Malformed Frontmatter

Invalid TOML will raise an `InvalidMetadataError`:

```
---
title = "Unclosed quote
---
Content here
```

## Best Practices

1. **Always include a title** - even if metadata is optional
2. **Use semantic versioning** - helps track prompt changes
3. **Add descriptions** - document the prompt's purpose
4. **Keep variables descriptive** - use `{customer_name}` not `{name}`
5. **Test your prompts** - ensure all variables are provided

## Validation

When reading metadata, TextPrompts validates header syntax and requires a mapping. Strict mode also checks the required fields and flag declarations. The loader expects a nonempty prompt body and UTF-8 file contents.

## File Extensions

TextPrompts works with any file extension -- just pass the path to `load_prompt()`:

```python
from textprompts import load_prompt

# Load a .prompt file
prompt = load_prompt("templates/system.prompt")

# Load a .md file
prompt = load_prompt("docs/guide.md")
```

<!-- {% endraw %} -->
