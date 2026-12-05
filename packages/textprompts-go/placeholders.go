package textprompts

import (
	"regexp"
	"sort"
	"strconv"
	"strings"
)

// Match escapes and placeholders in source order, before adjacent braces
// can be interpreted as a different token.
var placeholderPattern = regexp.MustCompile(`\{\{|\}\}|\{([^{}:]*)(?::[^{}]*)?\}`)

// ExtractPlaceholders finds all placeholder names in a template string.
// Returns a sorted slice of unique placeholder names.
func ExtractPlaceholders(text string) []string {
	matches := placeholderPattern.FindAllStringSubmatch(text, -1)

	// Collect unique placeholder names
	seen := make(map[string]struct{})
	var placeholders []string

	for _, match := range matches {
		if match[0] != "{{" && match[0] != "}}" {
			name := strings.TrimSpace(match[1])
			if _, exists := seen[name]; !exists {
				seen[name] = struct{}{}
				placeholders = append(placeholders, name)
			}
		}
	}

	// Sort for consistent ordering
	sort.Strings(placeholders)

	return placeholders
}

// ValidateFormatArgs checks that all placeholders have values provided.
// Returns a FormatError if any placeholders are missing.
func ValidateFormatArgs(placeholders []string, values map[string]interface{}) error {
	return validateFormatBindings(placeholders, nil, values)
}

func validateFormatBindings(placeholders []string, args []interface{}, values map[string]interface{}) error {
	missing := make([]string, 0, len(placeholders))
	provided := make([]string, 0, len(values)+len(args))

	for k := range values {
		provided = append(provided, k)
	}
	for idx := range args {
		provided = append(provided, strconv.Itoa(idx))
	}
	if len(args) > 0 {
		provided = append(provided, "")
	}
	sort.Strings(provided)

	for _, ph := range placeholders {
		if ph == "" && len(args) > 0 {
			continue
		}
		if _, exists := values[ph]; exists {
			continue
		}
		if idx, err := strconv.Atoi(ph); err == nil && idx >= 0 && idx < len(args) {
			continue
		}
		missing = append(missing, ph)
	}

	if len(missing) > 0 {
		sort.Strings(missing)

		return NewFormatError(missing, provided)
	}

	return nil
}

func countEmptyPlaceholders(text string) int {
	matches := placeholderPattern.FindAllStringSubmatch(text, -1)

	count := 0
	for _, match := range matches {
		if match[0] != "{{" && match[0] != "}}" && strings.TrimSpace(match[1]) == "" {
			count++
		}
	}

	return count
}
