defmodule TextPrompts.Saver do
  @moduledoc """
  Serialize a `TextPrompts.Prompt` (or a raw body string) back to disk
  with a TOML or YAML frontmatter block.

  ## Format selection

  Resolved in this order:

    1. Explicit `:format` option (`:toml` or `:yaml`).
    2. Inferred from the destination extension — `.yml` and `.yaml`
       both resolve to `:yaml`. Any other extension defaults to `:toml`.

  ## Emission scope

  Both emitters preserve scalar values and recursively serialize lists
  and maps with string keys. The `extras` map becomes top-level fields.
  TOML uses tables and arrays of tables and encodes each key as a literal segment;
  YAML uses flow collections and quoted strings.

  TOML has no null: top-level `nil` values are omitted for compatibility,
  while nested `nil` values return an invalid-metadata error. YAML preserves
  `nil` as null. Unsupported values or nested non-string mapping keys return
  an invalid-metadata error before writing either format. TOML output is
  checked against the bundled parser before writing; incompatible array
  shapes are rejected instead of producing an unreadable or lossy file.

  ## Telemetry

    * `[:text_prompts, :save, :start | :stop | :exception]` — same
      shape as the loader events, with `metadata.format` recording the
      resolved frontmatter format.
  """

  alias TextPrompts.Frontmatter.Toml
  alias TextPrompts.{Prompt, PromptMeta}

  @doc """
  Save `value` to `path`. `value` may be a `%TextPrompts.Prompt{}` or a
  bare string (in which case the file is written without frontmatter).

  ## Options

    * `:format` — `:toml` (default for non-YAML extensions) or `:yaml`.

  ## Examples

      iex> path = Path.join(System.tmp_dir!(), "tp_saver_doc.md")
      iex> :ok = TextPrompts.Saver.save(path, "body\\n")
      iex> body = File.read!(path)
      iex> File.rm!(path)
      iex> body
      "body\\n"
  """
  @spec save(Path.t(), Prompt.t() | String.t(), keyword()) ::
          :ok | {:error, Exception.t()}
  def save(path, value, opts \\ []) do
    opts = Keyword.validate!(opts, format: nil)
    format = resolve_format(path, opts[:format])
    start_meta = %{path: path, format: format}

    :telemetry.span(
      [:text_prompts, :save],
      start_meta,
      fn ->
        result = do_save(path, value, format)
        {result, start_meta}
      end
    )
  end

  @doc "Like `save/3` but raises on error."
  @spec save!(Path.t(), Prompt.t() | String.t(), keyword()) :: :ok
  def save!(path, value, opts \\ []) do
    case save(path, value, opts) do
      :ok -> :ok
      {:error, error} -> raise error
    end
  end

  # Backwards-compatible aliases.
  @doc false
  def save_prompt(path, value, opts \\ []), do: save(path, value, opts)
  @doc false
  def save_prompt!(path, value, opts \\ []), do: save!(path, value, opts)

  # ---------------------------------------------------------------------------
  # Internals
  # ---------------------------------------------------------------------------

  defp resolve_format(_path, format) when format in [:toml, :yaml], do: format

  defp resolve_format(path, nil) do
    case path |> Path.extname() |> String.downcase() do
      ext when ext in [".yml", ".yaml"] -> :yaml
      _ -> :toml
    end
  end

  defp resolve_format(_path, other) do
    raise ArgumentError,
          "format must be :toml or :yaml, got #{inspect(other)}"
  end

  defp do_save(path, %Prompt{} = prompt, format) do
    body = render_prompt(prompt, format)
    write(path, body)
  rescue
    error in TextPrompts.Error.InvalidMetadata -> {:error, %{error | path: path}}
  end

  defp do_save(path, body, _format) when is_binary(body) do
    write(path, body)
  end

  defp do_save(_path, other, _format) do
    {:error,
     %ArgumentError{
       message: "expected a %TextPrompts.Prompt{} or string, got: #{inspect(other)}"
     }}
  end

  defp write(path, body) do
    case File.write(path, body) do
      :ok ->
        :ok

      {:error, reason} ->
        {:error, %TextPrompts.Error.IO{action: "write", path: path, reason: reason}}
    end
  end

  defp render_prompt(%Prompt{prompt: body, meta: meta}, format) do
    meta_map = meta_to_ordered_pairs(meta || %PromptMeta{})

    if meta_map == [] do
      to_string(body || "")
    else
      header = render_header(meta_map, format)

      [
        "---\n",
        header,
        "---\n\n",
        to_string(body || "")
      ]
      |> IO.iodata_to_binary()
    end
  end

  # Produces an ordered list of `{key_string, value}` so output is stable
  # for round-trip tests.
  defp meta_to_ordered_pairs(%PromptMeta{} = meta) do
    base =
      [
        {"title", meta.title},
        {"description", meta.description},
        {"version", meta.version},
        {"author", meta.author},
        {"created", meta.created}
      ]
      |> Enum.reject(fn {_k, v} -> is_nil(v) end)

    extras =
      (meta.extras || %{})
      |> Enum.map(fn {k, v} -> {to_string(k), v} end)
      |> Enum.sort_by(fn {k, _} -> k end)

    base ++ extras
  end

  # ---------------------------------------------------------------------------
  # TOML emitter
  # ---------------------------------------------------------------------------

  defp render_header(pairs, :toml) do
    pairs = Enum.reject(pairs, fn {_key, value} -> is_nil(value) end)
    header = pairs |> toml_table([]) |> IO.iodata_to_binary()
    expected = Map.new(pairs, fn {key, value} -> {key, toml_roundtrip_value(value)} end)

    # Never complete a save if the current parser rejects or loses metadata.
    case Toml.parse(header) do
      {:ok, ^expected} ->
        header

      {:ok, _metadata} ->
        raise TextPrompts.Error.InvalidMetadata,
          reason: "TOML parser cannot round-trip these metadata values"

      {:error, error} ->
        raise error
    end
  end

  defp render_header(pairs, :yaml) do
    pairs
    |> Enum.map(&yaml_line/1)
    |> Enum.reject(&is_nil/1)
    |> Enum.map(&[&1, "\n"])
    |> IO.iodata_to_binary()
  end

  defp toml_roundtrip_value(%Date{} = date), do: Date.to_iso8601(date)
  defp toml_roundtrip_value(%DateTime{} = dt), do: DateTime.to_iso8601(dt)
  defp toml_roundtrip_value(list) when is_list(list), do: Enum.map(list, &toml_roundtrip_value/1)

  defp toml_roundtrip_value(map) when is_map(map) do
    Map.new(map, fn {key, value} -> {key, toml_roundtrip_value(value)} end)
  end

  defp toml_roundtrip_value(value), do: value

  defp toml_table(pairs, path) do
    {values, tables} =
      Enum.split_with(pairs, fn {_key, value} ->
        not toml_table_value?(value) and not toml_table_array?(value)
      end)

    fields = Enum.map(values, fn {key, value} -> [toml_line({key, value}), "\n"] end)

    sections =
      Enum.map(tables, fn {key, value} ->
        child_path = path ++ [key]
        name = Enum.map_join(child_path, ".", &toml_key/1)

        if toml_table_value?(value) do
          ["\n[", name, "]\n", toml_table(Enum.sort(value), child_path)]
        else
          Enum.map(value, fn table ->
            # The parser requires a comment for an otherwise empty array entry.
            body =
              if map_size(table) == 0,
                do: "# Empty table\n",
                else: toml_table(Enum.sort(table), child_path)

            ["\n[[", name, "]]\n", body]
          end)
        end
      end)

    [fields, sections]
  end

  defp toml_map?(value), do: is_map(value) and not is_struct(value)
  defp toml_table_value?(value), do: toml_map?(value) and map_size(value) > 0
  defp toml_table_array?([]), do: false
  defp toml_table_array?(list) when is_list(list), do: Enum.all?(list, &toml_map?/1)
  defp toml_table_array?(_value), do: false

  defp toml_line({key, value}) do
    "#{toml_key(key)} = #{toml_value(value)}"
  end

  defp toml_key(key) when is_binary(key) do
    if Regex.match?(~r/\A[A-Za-z0-9_-]+\z/, key), do: key, else: toml_value(key)
  end

  defp toml_key(key) do
    raise TextPrompts.Error.InvalidMetadata,
      field: inspect(key),
      reason: "TOML mapping keys must be strings"
  end

  defp toml_value(true), do: "true"
  defp toml_value(false), do: "false"
  defp toml_value(value) when is_integer(value), do: Integer.to_string(value)
  defp toml_value(value) when is_float(value), do: Float.to_string(value)
  defp toml_value(value) when is_binary(value), do: "\"#{escape_toml(value)}\""
  defp toml_value(%Date{} = date), do: "\"#{Date.to_iso8601(date)}\""
  defp toml_value(%DateTime{} = dt), do: "\"#{DateTime.to_iso8601(dt)}\""

  defp toml_value(list) when is_list(list) do
    "[#{Enum.map_join(list, ", ", &toml_value/1)}]"
  end

  defp toml_value(map) when is_map(map) and not is_struct(map) do
    items =
      map
      |> Enum.sort_by(fn {key, _} -> key end)
      |> Enum.map_join(", ", fn {key, value} -> "#{toml_key(key)} = #{toml_value(value)}" end)

    "{#{items}}"
  end

  defp toml_value(value) do
    raise TextPrompts.Error.InvalidMetadata,
      reason: "unsupported TOML metadata value: #{inspect(value)}"
  end

  defp escape_toml(text) do
    text |> String.to_charlist() |> Enum.map_join(&escape_toml_char/1)
  end

  defp escape_toml_char(?\\), do: "\\\\"
  defp escape_toml_char(?\"), do: "\\\""
  defp escape_toml_char(?\n), do: "\\n"
  defp escape_toml_char(?\r), do: "\\r"
  defp escape_toml_char(?\t), do: "\\t"

  defp escape_toml_char(char) when char < 0x20 or char == 0x7F do
    "\\u" <> (char |> Integer.to_string(16) |> String.pad_leading(4, "0"))
  end

  defp escape_toml_char(char), do: <<char::utf8>>

  # ---------------------------------------------------------------------------
  # YAML emitter
  # ---------------------------------------------------------------------------

  defp yaml_line({key, value}) do
    field =
      if key in ~w(title description version author created),
        do: key,
        else: quote_yaml_string(key)

    "#{field}: #{yaml_value(value)}"
  end

  defp yaml_value(nil), do: "null"
  defp yaml_value(true), do: "true"
  defp yaml_value(false), do: "false"
  defp yaml_value(value) when is_integer(value), do: Integer.to_string(value)
  defp yaml_value(value) when is_float(value), do: Float.to_string(value)
  defp yaml_value(%Date{} = d), do: quote_yaml_string(Date.to_iso8601(d))
  defp yaml_value(%DateTime{} = dt), do: quote_yaml_string(DateTime.to_iso8601(dt))
  defp yaml_value(value) when is_binary(value), do: quote_yaml_string(value)

  defp yaml_value(list) when is_list(list) do
    "[#{Enum.map_join(list, ", ", &yaml_value/1)}]"
  end

  defp yaml_value(map) when is_map(map) and not is_struct(map) do
    items =
      map
      |> Enum.sort_by(fn {key, _} -> key end)
      |> Enum.map_join(", ", fn {key, value} ->
        if not is_binary(key) do
          raise TextPrompts.Error.InvalidMetadata,
            field: inspect(key),
            reason: "YAML mapping keys must be strings"
        end

        "#{quote_yaml_string(key)}: #{yaml_value(value)}"
      end)

    "{#{items}}"
  end

  defp yaml_value(value) do
    raise TextPrompts.Error.InvalidMetadata,
      reason: "unsupported YAML metadata value: #{inspect(value)}"
  end

  # Always emit YAML strings as double-quoted to keep the emitter
  # bullet-proof for the bounded metadata shape.
  defp quote_yaml_string(text) do
    escaped =
      text
      |> String.replace("\\", "\\\\")
      |> String.replace("\"", "\\\"")
      |> String.replace("\n", "\\n")
      |> String.replace("\r", "\\r")
      |> String.replace("\t", "\\t")

    "\"#{escaped}\""
  end
end
