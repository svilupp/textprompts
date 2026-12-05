defmodule TextPrompts.SectionBoundariesTest do
  use ExUnit.Case, async: true

  test "an anchored sibling owns its anchor and its body starts after the actual heading" do
    for anchor <- [~s(<a id="two"></a>), "<!-- @id:two -->"] do
      doc = "# One\nfirst\n#{anchor}\n# Two\nsecond"
      assert {"first", true} = TextPrompts.get_section_text(doc, "one")
      assert {"second", true} = TextPrompts.get_section_text(doc, "two")
    end
  end
end
