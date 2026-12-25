fn main() {
    // Visual C++ çalışma zamanını exe'nin içine kat: VCRUNTIME140.dll olmayan
    // bilgisayarlarda da açılsın. Kalan ucrt, Windows 10 ve 11'in parçasıdır.
    for l in ["libvcruntimed", "vcruntime", "vcruntimed", "libcmtd", "msvcrt", "msvcrtd", "libucrt", "libucrtd"] {
        println!("cargo:rustc-link-arg-bins=/NODEFAULTLIB:{l}.lib");
    }
    for l in ["libcmt", "libvcruntime", "ucrt"] {
        println!("cargo:rustc-link-arg-bins=/DEFAULTLIB:{l}.lib");
    }
    println!("cargo:rerun-if-changed=assets/simge.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/simge.ico")
        .set("ProductName", "Huginn ve Muninn")
        .set("FileDescription", "Huginn ve Muninn")
        .compile()
        .expect("simge gömülemedi");
}
