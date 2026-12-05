package textprompts

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestSectionFileMetadata(t *testing.T) {
	path := filepath.Join(t.TempDir(), "source.txt")
	headers := []string{
		"title = \"Outer\"\ndescription = \"Document\"\nversion = \"1\"\ncustom = \"kept\"",
		"title: Outer\ndescription: Document\nversion: \"1\"\ncustom: kept",
	}
	for _, header := range headers {
		source := "---\n" + header + "\n---\n# Heading {heading_var}\n<note id=\"chosen\">\nHello {name}\n</note>\n<note id=\"other\">Other {unrelated}</note>"
		if err := os.WriteFile(path, []byte(source), 0o600); err != nil {
			t.Fatal(err)
		}
		for _, mode := range []MetadataMode{ModeAllow, ModeStrict} {
			prompt, err := LoadSection(path, "chosen", WithMetadataMode(mode))
			if err != nil {
				t.Fatal(err)
			}
			if prompt.Meta.GetTitle() != "Outer" || prompt.Meta.Extras["custom"] != "kept" {
				t.Fatalf("lost outer metadata: %#v", prompt.Meta)
			}
			rendered, err := prompt.Format(map[string]interface{}{"name": "Ada"})
			if err != nil || rendered != "\nHello Ada\n" {
				t.Fatalf("selected-only render: %q, %v", rendered, err)
			}
		}
		ignored, err := LoadSection(path, "chosen", WithMetadataMode(ModeIgnore))
		if err != nil || ignored.Meta.GetTitle() != "source" {
			t.Fatalf("ignore metadata: %#v, %v", ignored, err)
		}
	}
	literal := "---\ntitle = \"Inner\"\ndescription = \"Inner\"\nversion = \"1\"\n---\nHello {name}"
	if err := os.WriteFile(path, []byte("<note id=\"literal\">"+literal+"</note>"), 0o600); err != nil {
		t.Fatal(err)
	}
	_, strictErr := LoadSection(path, "literal", WithMetadataMode(ModeStrict))
	var missing *MissingMetadataError
	if !errors.As(strictErr, &missing) {
		t.Fatalf("strict missing outer metadata: %v", strictErr)
	}
	for _, mode := range []MetadataMode{ModeAllow, ModeIgnore} {
		prompt, err := LoadSection(path, "literal", WithMetadataMode(mode))
		if err != nil {
			t.Fatal(err)
		}
		rendered, err := prompt.Format(map[string]interface{}{"name": "Ada"})
		if err != nil || rendered != strings.ReplaceAll(literal, "{name}", "Ada") || prompt.Meta.GetTitle() != "source" {
			t.Fatalf("inner header must remain body: %q, %#v, %v", rendered, prompt.Meta, err)
		}
	}
	if err := os.WriteFile(path, []byte("---\n"+headers[0]+"\n---\n<note id=\"literal\">"+literal+"</note>"), 0o600); err != nil {
		t.Fatal(err)
	}
	prompt, err := LoadSection(path, "literal", WithMetadataMode(ModeStrict))
	if err != nil {
		t.Fatal(err)
	}
	rendered, err := prompt.Format(map[string]interface{}{"name": "Ada"})
	if err != nil || rendered != strings.ReplaceAll(literal, "{name}", "Ada") || prompt.Meta.GetTitle() != "Outer" {
		t.Fatalf("outer header with literal section: %q, %#v, %v", rendered, prompt.Meta, err)
	}
}
