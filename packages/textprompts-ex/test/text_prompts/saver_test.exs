defmodule TextPrompts.SaverTest do
  use ExUnit.Case, async: false

  @moduletag :tmp_dir

  alias TextPrompts.{Loader, Prompt, PromptMeta, Saver}

  defp tmp_path(dir, suffix \\ ".txt") do
    name = "textprompts-saver-#{System.unique_integer([:positive])}#{suffix}"
    Path.join(dir, name)
  end

  describe "format selection" do
    test ":format option wins over the extension", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yml")

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{title: "T", description: "D", version: "1"}
      }

      assert :ok = Saver.save(path, prompt, format: :toml)
      content = File.read!(path)
      # TOML uses `=` while YAML uses `:`.
      assert content =~ "title = \"T\""
    end

    test "infers :yaml from .yaml extension", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{title: "T", description: "D", version: "1"}
      }

      assert :ok = Saver.save(path, prompt)
      content = File.read!(path)
      assert content =~ ~s(title: "T")
      refute content =~ "title = "
    end

    test "infers :yaml from .yml extension", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yml")
      prompt = %Prompt{path: path, prompt: "body\n", meta: %PromptMeta{title: "T"}}

      assert :ok = Saver.save(path, prompt)
      assert File.read!(path) =~ ~s(title: "T")
    end

    test "defaults to TOML for .txt and other extensions", %{tmp_dir: dir} do
      path = tmp_path(dir, ".txt")
      prompt = %Prompt{path: path, prompt: "body\n", meta: %PromptMeta{title: "T"}}

      assert :ok = Saver.save(path, prompt)
      assert File.read!(path) =~ ~s(title = "T")
    end

    test "rejects an unknown format option", %{tmp_dir: dir} do
      path = tmp_path(dir)
      prompt = %Prompt{path: path, prompt: "body", meta: %PromptMeta{title: "T"}}

      assert_raise ArgumentError, fn ->
        Saver.save(path, prompt, format: :json)
      end
    end
  end

  describe "round trip" do
    test "TOML frontmatter survives load → save → load", %{tmp_dir: dir} do
      path1 = tmp_path(dir)
      path2 = tmp_path(dir)

      File.write!(
        path1,
        "---\ntitle = \"Greeting\"\ndescription = \"Says hi\"\nversion = \"1.0.0\"\nauthor = \"Ada\"\n---\nHello {name}\n"
      )

      prompt1 = Loader.load!(path1)
      assert :ok = Saver.save(path2, prompt1, format: :toml)
      prompt2 = Loader.load!(path2)

      assert prompt2.meta.title == "Greeting"
      assert prompt2.meta.description == "Says hi"
      assert prompt2.meta.version == "1.0.0"
      assert prompt2.meta.author == "Ada"
      assert prompt2.prompt == "Hello {name}\n"
    end

    test "YAML frontmatter survives load → save → load", %{tmp_dir: dir} do
      path1 = tmp_path(dir, ".yaml")
      path2 = tmp_path(dir, ".yaml")

      File.write!(
        path1,
        "---\ntitle: Greeting\ndescription: Says hi\nversion: \"1.0.0\"\nauthor: Ada\n---\nHello {name}\n"
      )

      prompt1 = Loader.load!(path1)
      assert :ok = Saver.save(path2, prompt1)
      prompt2 = Loader.load!(path2)

      assert prompt2.meta.title == "Greeting"
      assert prompt2.meta.description == "Says hi"
      assert prompt2.meta.version == "1.0.0"
      assert prompt2.meta.author == "Ada"
      assert prompt2.prompt == "Hello {name}\n"
    end

    test "extras keys round-trip in TOML", %{tmp_dir: dir} do
      path = tmp_path(dir)

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{
          title: "T",
          description: "D",
          version: "1",
          extras: %{"tags" => ["a", "b"], "lucky" => 7, "shipped" => true}
        }
      }

      assert :ok = Saver.save(path, prompt, format: :toml)
      reloaded = Loader.load!(path)
      assert reloaded.meta.extras["tags"] == ["a", "b"]
      assert reloaded.meta.extras["lucky"] == 7
      assert reloaded.meta.extras["shipped"] == true
    end

    test "extras keys round-trip in YAML", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{
          title: "T",
          description: "D",
          version: "1",
          extras: %{"tags" => ["a", "b"], "lucky" => 7}
        }
      }

      assert :ok = Saver.save(path, prompt)
      reloaded = Loader.load!(path)
      assert reloaded.meta.extras["tags"] == ["a", "b"]
      assert reloaded.meta.extras["lucky"] == 7
    end
  end

  describe "recursive YAML extras" do
    test "YAML quotes control bytes in nested strings", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")
      value = <<"a", 8, 12, 127, 0x85::utf8, 0x2028::utf8, "b">>

      prompt = %Prompt{
        path: path,
        prompt: "Body",
        meta: %PromptMeta{extras: %{"labels" => [value]}}
      }

      assert :ok = Saver.save(path, prompt, format: :yaml)
      assert Loader.load!(path).meta.extras == prompt.meta.extras
    end

    test "quoted root keys survive load, save and reload", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")

      File.write!(path, """
      ---
      title: "Original"
      "# labels": "keep"
      "group: name": "kept too"
      "": "empty key"
      owner: {"# labels": "nested"}
      ---
      Body
      """)

      original = Loader.load!(path)
      assert original.meta.extras["# labels"] == "keep"
      assert :ok = Saver.save(path, original, format: :yaml)
      assert Loader.load!(path).meta == original.meta
    end

    test "nested maps, collections, and the scalar-list control survive", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")

      extras = %{
        "settings" => %{"tone" => "warm", "nested" => %{"enabled" => true}},
        "tags" => ["a", "b"],
        "records" => [%{"a.b" => [1, nil, false]}, %{}],
        "empty" => []
      }

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{title: "T", extras: extras}
      }

      on_exit(fn -> File.rm(path) end)
      assert :ok = TextPrompts.save(path, prompt, format: :yaml)
      assert TextPrompts.load!(path).meta.extras == extras
    end

    test "unsupported nested values return a typed error before overwriting", %{tmp_dir: dir} do
      path = tmp_path(dir, ".yaml")
      File.write!(path, "original")
      on_exit(fn -> File.rm(path) end)

      prompt = %Prompt{
        path: path,
        prompt: "body",
        meta: %PromptMeta{extras: %{"map" => %{"bad" => {:tuple}}}}
      }

      assert {:error, %TextPrompts.Error.InvalidMetadata{path: ^path}} =
               TextPrompts.save(path, prompt, format: :yaml)

      assert File.read!(path) == "original"
    end
  end

  describe "recursive TOML extras" do
    for format <- [:toml, :yaml] do
      test "loaded settings and scalar-list control survive #{format}", %{tmp_dir: dir} do
        input = tmp_path(dir, ".yaml")
        output = tmp_path(dir)

        on_exit(fn ->
          File.rm(input)
          File.rm(output)
        end)

        File.write!(
          input,
          "---\ntitle: T\nsettings:\n  tone: warm\n  nested:\n    enabled: true\ntags: [a, b]\n---\nHello {name}\n"
        )

        original = TextPrompts.load!(input)
        assert :ok = TextPrompts.save(output, original, format: unquote(format))
        loaded = TextPrompts.load!(output)
        assert loaded.meta.extras == original.meta.extras
        assert loaded.prompt == original.prompt

        assert {:ok, "Hello Ada\n"} =
                 TextPrompts.PromptString.format(TextPrompts.PromptString.new(loaded.prompt),
                   name: "Ada"
                 )
      end
    end

    test "TOML collections and literal key segments round-trip", %{tmp_dir: dir} do
      path = tmp_path(dir)
      on_exit(fn -> File.rm(path) end)

      keys = [
        "team.name",
        "space key",
        "quote\"key",
        "slash\\key",
        "",
        "café",
        "line\nkey",
        "tab\tkey",
        "bare_key"
      ]

      nested = Map.new(keys, &{&1, %{"inner.key" => [%{"tone" => "warm"}, %{}]}})

      extras =
        Map.merge(nested, %{
          "list" => [[1, 2], [3]],
          "empty" => [],
          "map" => %{},
          "number" => 7,
          "float" => 0.5,
          "bool" => false
        })

      prompt = %Prompt{
        path: path,
        prompt: "body\n",
        meta: %PromptMeta{title: "T", extras: extras}
      }

      assert :ok = TextPrompts.save(path, prompt, format: :toml)
      assert TextPrompts.load!(path).meta.extras == extras
    end

    test "TOML top-level nil is omitted and other valid scalars survive", %{tmp_dir: dir} do
      path = tmp_path(dir)
      on_exit(fn -> File.rm(path) end)

      extras = %{
        "omitted" => nil,
        "int" => 42,
        "float" => 0.5,
        "bool" => true,
        "text" => "line\nwith\ttab",
        "date" => ~D[2024-06-15],
        "datetime" => ~U[2024-06-15 12:34:56Z]
      }

      prompt = %Prompt{path: path, prompt: "body", meta: %PromptMeta{title: "T", extras: extras}}
      assert :ok = TextPrompts.save(path, prompt, format: :toml)

      expected =
        extras
        |> Map.delete("omitted")
        |> Map.put("date", "2024-06-15")
        |> Map.put("datetime", "2024-06-15T12:34:56Z")

      assert TextPrompts.load!(path).meta.extras == expected
    end

    test "failed TOML save! leaves a missing destination absent", %{tmp_dir: dir} do
      path = tmp_path(dir)

      prompt = %Prompt{
        path: path,
        prompt: "body",
        meta: %PromptMeta{extras: %{"bad" => {:tuple}}}
      }

      assert_raise TextPrompts.Error.InvalidMetadata, fn ->
        TextPrompts.save!(path, prompt, format: :toml)
      end

      refute File.exists?(path)
    end

    test "unsupported TOML values return typed errors before overwriting", %{tmp_dir: dir} do
      for extras <- [
            %{"bad" => {:tuple}},
            %{"settings" => %{"bad" => {:tuple}}},
            %{"items" => [1, nil]},
            %{"items" => [1, true]},
            %{"items" => [[%{"a" => 1}]]},
            %{"settings" => %{"null" => nil}},
            %{"settings" => %{1 => "non-string key"}},
            %{"items" => [%{"bad" => self()}]}
          ] do
        path = tmp_path(dir)
        on_exit(fn -> File.rm(path) end)
        File.write!(path, "original")
        prompt = %Prompt{path: path, prompt: "body", meta: %PromptMeta{extras: extras}}

        assert {:error, %TextPrompts.Error.InvalidMetadata{path: ^path}} =
                 TextPrompts.save(path, prompt, format: :toml)

        assert File.read!(path) == "original"
      end
    end
  end

  describe "save bare strings" do
    test "writes string body without frontmatter", %{tmp_dir: dir} do
      path = tmp_path(dir)
      assert :ok = Saver.save(path, "just a body")
      assert File.read!(path) == "just a body"
    end
  end

  describe "telemetry" do
    test "emits :start and :stop events", %{tmp_dir: dir} do
      ref = make_ref()
      parent = self()

      :telemetry.attach_many(
        "saver-success-#{inspect(ref)}",
        [
          [:text_prompts, :save, :start],
          [:text_prompts, :save, :stop]
        ],
        fn event, measurements, metadata, _ ->
          send(parent, {ref, event, measurements, metadata})
        end,
        nil
      )

      try do
        path = tmp_path(dir)
        prompt = %Prompt{path: path, prompt: "x", meta: %PromptMeta{title: "T"}}

        assert :ok = Saver.save(path, prompt, format: :toml)

        assert_receive {^ref, [:text_prompts, :save, :start], %{}, %{path: ^path, format: :toml}}

        assert_receive {^ref, [:text_prompts, :save, :stop], %{duration: _},
                        %{path: ^path, format: :toml}}
      after
        :telemetry.detach("saver-success-#{inspect(ref)}")
      end
    end
  end
end
