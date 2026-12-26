use std::path::PathBuf;

use base64::Engine as _;

/// A temporary file of the kitty graphics protocol (`t=t`) holding `bytes`, unique
/// to this process and `name`, and its path in base64, the data of the command.
pub fn temp_image_file(name: &str, bytes: &[u8]) -> (PathBuf, String) {
    let path = std::env::temp_dir().join(format!(
        "graphene-{}-tty-graphics-protocol-{name}",
        std::process::id()
    ));
    std::fs::write(&path, bytes).unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(path.to_str().unwrap());
    (path, data)
}
