pub fn processor() -> String {
    rustix::system::uname()
        .machine()
        .to_string_lossy()
        .replace("arm64", "aarch64")
}
