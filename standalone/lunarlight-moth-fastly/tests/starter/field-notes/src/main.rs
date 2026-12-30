//! The program Fastly runs for each request: the application answers it.

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    field_notes::host::served();
}
