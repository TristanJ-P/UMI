fn main() {
    write_icon();
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "snapshot",
            "add_item",
            "edit_item",
            "delete_item",
            "make_pack",
            "save_pack",
        ]),
    ))
    .expect("build");
}

fn write_icon() {
    let dir = std::path::Path::new("icons");
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("icon.png");
    if path.exists() {
        return;
    }
    let bytes = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 32, 0, 0, 0, 32, 8,
        6, 0, 0, 0, 115, 122, 122, 244, 0, 0, 0, 47, 73, 68, 65, 84, 120, 218, 237, 206, 33, 1, 0,
        0, 8, 3, 48, 162, 16, 141, 40, 52, 135, 24, 55, 19, 243, 171, 158, 189, 164, 18, 16, 16,
        16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 16, 72, 7, 30, 27, 162, 252, 106, 189, 146,
        164, 73, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let _ = std::fs::write(path, bytes);
}
