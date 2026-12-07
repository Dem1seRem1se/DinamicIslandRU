fn main() {
    println!("cargo:rerun-if-changed=../assets/Dynamic_Island_RU.ico");

    // Check the compilation target rather than the build-script host so
    // cross-compiling to Windows also embeds the application icon.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../assets/Dynamic_Island_RU.ico");
        if let Err(error) = resource.compile() {
            panic!("Не удалось встроить иконку Dynamic Island RU в EXE: {error}");
        }
    }
}
