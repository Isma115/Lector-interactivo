fn main() {
    println!("cargo:rerun-if-changed=build/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("build/icon.ico")
        .compile()
        .unwrap();
}
