// Puts the icon inside rstats.exe. Does nothing on other systems
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/rstats.ico");
        res.compile().expect("could not add the icon");
    }
}
