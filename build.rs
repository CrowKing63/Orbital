fn main() {
    winres::WindowsResource::new()
        .set_manifest_file("src/windows.manifest")
        .set_icon("src/Orbital.ico")
        .compile();
}
