fn main() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../assets/Dynamic_Island_RU.ico");
        if let Err(error) = resource.compile() {
            panic!("Не удалось встроить иконку Dynamic Island RU в EXE: {error}");
        }
    }
}
