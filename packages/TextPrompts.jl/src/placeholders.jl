"""
Placeholder extraction and validation utilities.
"""

# Consume a doubled literal brace or one substitution in source order.
const TEMPLATE_TOKEN = r"\{\{|\}\}|\{([^{}:]+)(?::[^{}]*)?\}"

"""
    extract_placeholders(text::AbstractString) -> Set{String}

Extract placeholder names from a format string.

Handles:
- Named placeholders: `{name}`
- Positional placeholders: `{0}`, `{1}`
- Format specifiers: `{value:02d}`, `{price:.2f}`
- Escaped braces: `{{literal}}` (ignored)
- Empty placeholders: `{}` (ignored)

# Arguments
- `text::AbstractString`: The format string to analyze

# Returns
A `Set{String}` of unique placeholder names.

# Examples
```julia
extract_placeholders("Hello, {name}!")  # Set(["name"])
extract_placeholders("{a} and {b} and {a}")  # Set(["a", "b"])
extract_placeholders("{{escaped}} and {real}")  # Set(["real"])
extract_placeholders("{0} {1} {2}")  # Set(["0", "1", "2"])
```
"""
function extract_placeholders(text::AbstractString)::Set{String}
    placeholders = Set{String}()

    for m in eachmatch(TEMPLATE_TOKEN, text)
        isnothing(m.captures[1]) && continue
        name = strip(m.captures[1])
        if !isempty(name)
            push!(placeholders, name)
        end
    end

    return placeholders
end

"""
    validate_format_args(placeholders::Set{String}, provided::Dict{String, Any})

Validate that all required placeholders have values provided.

# Arguments
- `placeholders::Set{String}`: The set of required placeholder names
- `provided::Dict{String, Any}`: The provided argument values

# Throws
- `PlaceholderError`: If any placeholders are missing values
"""
function validate_format_args(placeholders::Set{String}, provided::Dict{String, Any})
    provided_keys = Set(keys(provided))
    missing_keys = setdiff(placeholders, provided_keys)

    if !isempty(missing_keys)
        throw(PlaceholderError(sort(collect(missing_keys))))
    end

    return nothing
end

"""
    get_placeholder_info(text::AbstractString) -> NamedTuple

Get detailed information about placeholders in a format string.

# Returns
A named tuple with fields:
- `count::Int`: Number of unique placeholders
- `names::Set{String}`: Set of placeholder names
- `has_positional::Bool`: Whether there are positional placeholders (0, 1, 2, ...)
- `has_named::Bool`: Whether there are named placeholders
- `is_mixed::Bool`: Whether there are both positional and named placeholders

# Examples
```julia
info = get_placeholder_info("Hello, {name}!")
# (count=1, names=Set(["name"]), has_positional=false, has_named=true, is_mixed=false)
```
"""
function get_placeholder_info(text::AbstractString)
    names = extract_placeholders(text)

    # Check for positional vs named
    positional = Set{String}()
    named = Set{String}()

    for name in names
        if all(isdigit, name)
            push!(positional, name)
        else
            push!(named, name)
        end
    end

    return (
        count = length(names),
        names = names,
        has_positional = !isempty(positional),
        has_named = !isempty(named),
        is_mixed = !isempty(positional) && !isempty(named)
    )
end

"""
    _substitute_placeholders(text::AbstractString, values::Dict{String, Any}) -> String

Internal function to substitute placeholders with values.

Handles escaped braces by preserving them.
"""
function _substitute_placeholders(text::AbstractString, values::Dict{String, Any})::String
    return replace(text, TEMPLATE_TOKEN => function(token)
        token == "{{" && return "{"
        token == "}}" && return "}"
        name = strip(match(TEMPLATE_TOKEN, token).captures[1])
        return haskey(values, name) ? string(values[name]) : token
    end)
end
