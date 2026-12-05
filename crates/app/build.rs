//! Runs tauri-build. A release build must enable `custom-protocol`, or the binary would
//! load the Vite dev server at `devUrl` in place of the embedded `ui/dist`.

fn main() {
    let release = std::env::var("PROFILE").as_deref() == Ok("release");
    let embedded = std::env::var_os("CARGO_FEATURE_CUSTOM_PROTOCOL").is_some();
    if release && !embedded {
        panic!(
            "release builds of luncher-app need `--features custom-protocol` \
             (run `bun run build` in crates/app/ui first)"
        );
    }
    tauri_build::build();
}
