package textprompts

import "testing"

func TestAnchoredSiblingBodies(t *testing.T) {
	for _, anchor := range []string{`<a id="two"></a>`, `<!-- @id:two -->`} {
		doc := "# One\nfirst\n" + anchor + "\n# Two\nsecond"
		for id, want := range map[string]string{"one": "first", "two": "second"} {
			got, ok := GetSectionText(doc, id)
			if !ok || got != want {
				t.Fatalf("%s body = %q, found = %v, want %q", id, got, ok, want)
			}
		}
	}
}
