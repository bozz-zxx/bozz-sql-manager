fn main() {
    // tauri-build::is_dev() reads DEP_TAURI_DEV, which only exists when the tauri
    // crate is a dependency. Tests disable the gui feature so they can compile
    // without WebKit, and must skip the Tauri build script.
    if std::env::var_os("CARGO_FEATURE_GUI").is_some() {
        tauri_build::build();
    }
}
