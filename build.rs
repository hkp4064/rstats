fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        // ... your existing icon / manifest setup ...
        res.compile().unwrap();
    }
}
