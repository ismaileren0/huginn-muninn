fn main() {
    println!("cargo:rerun-if-changed=assets/simge.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/simge.ico")
        .set("ProductName", "Huginn ve Muninn")
        .set("FileDescription", "Huginn ve Muninn")
        .compile()
        .expect("simge gömülemedi");
}
