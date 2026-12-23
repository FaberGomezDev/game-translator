fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "Game Translator");
    res.set("FileDescription", "Game Translator");
    res.compile().expect("no se pudo incrustar el icono");
}
