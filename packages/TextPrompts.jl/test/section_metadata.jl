using Test
using TextPrompts

@testset "Section file metadata" begin
    mktempdir() do directory
        path = joinpath(directory, "source.txt")
        headers = [
            "title = \"Outer\"\ndescription = \"Document\"\nversion = \"1\"\ncustom = \"kept\"",
            "title: Outer\ndescription: Document\nversion: \"1\"\ncustom: kept",
        ]
        for header in headers
            write(path, "---\n" * header * "\n---\n# Heading {heading_var}\n<note id=\"chosen\">\nHello {name}\n</note>\n<note id=\"other\">Other {unrelated}</note>")
            for mode in (:allow, :strict)
                prompt = load_section(path, "chosen"; meta=mode)
                @test prompt.meta.title == "Outer"
                @test prompt.meta.extras["custom"] == "kept"
                @test prompt(; name="Ada") == "Hello Ada"
                @test prompt.placeholders == Set(["name"])
            end
            ignored = load_section(path, "chosen"; meta=:ignore)
            @test ignored.meta.title == "source"
            @test ignored(; name="Ada") == "Hello Ada"
        end
        literal = "---\ntitle = \"Inner\"\ndescription = \"Inner\"\nversion = \"1\"\n---\nHello {name}"
        write(path, "<note id=\"literal\">\n" * literal * "\n</note>")
        @test_throws TextPrompts.MissingMetadataError load_section(path, "literal"; meta=:strict)
        for mode in (:allow, :ignore)
            prompt = load_section(path, "literal"; meta=mode)
            @test prompt.meta.title == "source"
            @test prompt(; name="Ada") == replace(literal, "{name}" => "Ada")
        end
        write(path, "---\n" * headers[1] * "\n---\n<note id=\"literal\">\n" * literal * "\n</note>")
        prompt = load_section(path, "literal"; meta=:strict)
        @test prompt.meta.title == "Outer"
        @test prompt(; name="Ada") == replace(literal, "{name}" => "Ada")
    end
end
