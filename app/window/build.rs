fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles)
        .with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config)?;
    // What Windows shows for the program: in its folder, on the taskbar, and in the list of what is running.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo::rerun-if-changed=packaging/umvc2-naomi.ico");
        winresource::WindowsResource::new()
            .set_icon("packaging/umvc2-naomi.ico")
            .set("FileDescription", "Ultimate Marvel vs. Capcom 2 for NAOMI")
            .set("ProductName", "umvc2-naomi")
            .compile()?;
    }
    Ok(())
}
