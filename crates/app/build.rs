fn main() {
    // The Tauri build embeds the Vite output. Cargo does not otherwise notice when `ui/dist`
    // changes, so keep the generated entry point as an input and refresh the embedded assets.
    println!("cargo:rerun-if-changed=../../ui/dist/index.html");
    tauri_build::build();
}
