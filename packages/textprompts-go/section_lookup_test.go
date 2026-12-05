package textprompts

import "testing"

func TestNormalizedLookupSkipsPreamble(t *testing.T) {
	doc := "Intro text\n# Section\nCorrect body"
	for _, query := range []string{"section", "Section", " SECTION! "} {
		body, ok := GetSectionText(doc, query)
		if !ok || body != "Correct body" {
			t.Fatalf("%q returned %q, found %v", query, body, ok)
		}
	}
	for _, doc := range []string{"Intro text", "Intro text\n# Other\nBody"} {
		if body, ok := GetSectionText(doc, "Section"); ok {
			t.Fatalf("unregistered section returned %q", body)
		}
	}
}
