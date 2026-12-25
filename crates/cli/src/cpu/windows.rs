pub fn processor() -> String {
    std::env::var("PROCESSOR_ARCHITECTURE")
        .unwrap_or_default()
        .replace("AMD64", "x86_64")
        .replace("ARM64", "aarch64")
}
