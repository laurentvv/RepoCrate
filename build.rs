//! Embeds the icon and version metadata into the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/repocrate.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/repocrate.ico")
            .set("ProductName", "RepoCrate")
            .set(
                "FileDescription",
                "RepoCrate - pick files, count tokens, paste into any LLM",
            )
            .set("LegalCopyright", "MIT License - RepoCrate contributors");
        if let Err(e) = res.compile() {
            // A missing resource compiler must not break the build: warn and continue.
            println!("cargo:warning=could not embed Windows resources: {e}");
        }
    }
}
