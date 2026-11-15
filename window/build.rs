fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "snapshot",
            "add_item",
            "edit_item",
            "delete_item",
            "delete_all",
            "export_all",
            "make_pack",
            "save_pack",
        ]),
    ))
    .expect("build");
}
