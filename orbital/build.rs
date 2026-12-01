fn main() {
    winres::WindowsResource::new()
        .set_manifest_file("src/windows.manifest")
        .compile();
}
