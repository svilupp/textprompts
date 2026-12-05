defmodule TextPrompts.SectionLookupTest do
  use ExUnit.Case, async: true

  test "normalized anchor lookup skips unregistered preamble IDs" do
    doc = "Intro text\n# Section\nCorrect body"

    for query <- ["section", "Section", " SECTION! "] do
      assert {"Correct body", true} = TextPrompts.get_section_text(doc, query)
    end

    assert {nil, false} = TextPrompts.get_section_text("Intro text", "Section")
    assert {nil, false} = TextPrompts.get_section_text("Intro text\n# Other\nBody", "Section")
  end
end
