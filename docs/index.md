# TextPrompts Documentation

TextPrompts loads prompt files in Python so you can edit them alongside the code that uses them.

## Overview

TextPrompts solves the common problem of managing prompts in AI applications. Instead of embedding prompts in your source code (where they get mangled by formatters) or using complex prompt management systems, TextPrompts lets you store prompts in simple `.txt` files with optional metadata.

## Key Features

- **Metadata parsing** with Pydantic v2, PyYAML and Python’s built-in TOML reader
- **Simple TOML frontmatter** with `---` delimiters
- **PromptString** class prevents format() errors
- **Single-file loading** with `load_prompt(path)`
- **Command-line inspection** of the prompt body or metadata JSON
- **Comprehensive error handling**
- **Full type hints** and IDE support

## Quick Example

**prompt.txt**:
```
---
title = "Customer Support"
version = "1.0.0"
---

Hello {customer_name},

Thank you for contacting us about {issue_type}.
We'll resolve this promptly.

Best regards,
{agent_name}
```

**Python code**:
```python
from textprompts import load_prompt, set_metadata

# Optionally, configure metadata parsing
set_metadata("allow")  # optional!

# Or set via environment variable before import
# export TEXTPROMPTS_METADATA_MODE=allow

prompt = load_prompt("prompt.txt")
response = prompt.prompt.format(
    customer_name="Alice",
    issue_type="billing",
    agent_name="Bob"
)
```

## Installation

```bash
pip install textprompts
# or
uv add textprompts
```

## Next Steps

- [Getting Started Guide](getting-started.md)
- [File Format Reference](file-format.md)
- [API Reference](api-reference.md)
- [Examples](examples.md)
- [Integration Guides](integrations.md)