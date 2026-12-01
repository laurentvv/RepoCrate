//! Map file names to Markdown code-fence language identifiers.

use std::borrow::Cow;
use std::path::Path;

/// Language identifier for a Markdown code fence. Unknown extensions give the extension
/// itself (as PasteMax does); files without one give `"text"`.
pub fn for_path(path: &str) -> Cow<'static, str> {
    Cow::Borrowed(match known(path) {
        Some(id) => id,
        None => {
            return Path::new(path)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| Cow::Owned(e.to_ascii_lowercase()))
                .unwrap_or(Cow::Borrowed("text"));
        }
    })
}

fn known(path: &str) -> Option<&'static str> {
    let p = Path::new(path);
    let name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    // Whole-name matches first (files without a meaningful extension).
    match name.as_str() {
        "dockerfile" | "containerfile" => return Some("dockerfile"),
        "makefile" | "gnumakefile" => return Some("makefile"),
        "cmakelists.txt" => return Some("cmake"),
        "justfile" => return Some("just"),
        "gemfile" | "rakefile" | "podfile" | "vagrantfile" => return Some("ruby"),
        ".gitignore" | ".dockerignore" | ".gitattributes" | ".npmignore" => {
            return Some("gitignore");
        }
        ".env" | ".env.local" | ".env.example" => return Some("dotenv"),
        ".bashrc" | ".zshrc" | ".profile" | ".bash_profile" => return Some("bash"),
        ".editorconfig" => return Some("ini"),
        _ => {}
    }

    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    Some(match ext.as_str() {
        "rs" => "rust",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "py" | "pyw" | "pyi" => "python",
        "go" => "go",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "scala" | "sc" => "scala",
        "c" => "c",
        "h" => "c",
        "cpp" | "cc" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "ipp" | "inl" => "cpp",
        "cs" => "csharp",
        "fs" | "fsi" | "fsx" => "fsharp",
        "vb" => "vbnet",
        "swift" => "swift",
        "m" => "objectivec",
        "mm" => "objectivecpp",
        "rb" => "ruby",
        "php" => "php",
        "pl" | "pm" => "perl",
        "lua" => "lua",
        "r" => "r",
        "jl" => "julia",
        "dart" => "dart",
        "ex" | "exs" => "elixir",
        "erl" | "hrl" => "erlang",
        "hs" | "lhs" => "haskell",
        "ml" | "mli" => "ocaml",
        "clj" | "cljs" | "cljc" | "edn" => "clojure",
        "zig" => "zig",
        "nim" => "nim",
        "v" | "sv" | "svh" => "verilog",
        "vhd" | "vhdl" => "vhdl",
        "sol" => "solidity",
        "gd" => "gdscript",
        "glsl" | "vert" | "frag" | "comp" => "glsl",
        "hlsl" => "hlsl",
        "wgsl" => "wgsl",
        "sh" | "bash" | "zsh" | "fish" => "bash",
        "ps1" | "psm1" | "psd1" => "powershell",
        "bat" | "cmd" => "batch",
        "html" | "htm" | "xhtml" => "html",
        "vue" => "vue",
        "svelte" => "svelte",
        "astro" => "astro",
        "css" => "css",
        "scss" => "scss",
        "sass" => "sass",
        "less" => "less",
        "json" | "jsonc" | "json5" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "ini" | "cfg" | "conf" | "properties" => "ini",
        "xml" | "xsd" | "xsl" | "xslt" | "plist" | "csproj" | "vbproj" | "props" | "targets"
        | "resx" | "xaml" | "svg" => "xml",
        "md" | "markdown" | "mdx" => "markdown",
        "rst" => "rst",
        "tex" | "sty" | "cls" => "latex",
        "sql" => "sql",
        "graphql" | "gql" => "graphql",
        "proto" => "protobuf",
        "tf" | "tfvars" | "hcl" => "hcl",
        "nix" => "nix",
        "cmake" => "cmake",
        "gradle" => "groovy",
        "groovy" => "groovy",
        "dockerfile" => "dockerfile",
        "diff" | "patch" => "diff",
        "csv" => "csv",
        "txt" | "log" => "text",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::for_path;

    #[test]
    fn maps_common_files() {
        assert_eq!(for_path("src/main.rs"), "rust");
        assert_eq!(for_path("a/b/App.TSX"), "tsx");
        assert_eq!(for_path("Dockerfile"), "dockerfile");
        assert_eq!(for_path("config/settings.yml"), "yaml");
        assert_eq!(for_path("README"), "text");
        assert_eq!(for_path("img/logo.PNG"), "png");
        assert_eq!(for_path(".gitignore"), "gitignore");
    }
}
