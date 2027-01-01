use super::*;

#[test]
fn the_last_format_is_read_back_and_markdown_comes_first() {
    let dir = std::env::temp_dir().join(format!("graphene-export-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join(EXPORT_FILE);
    assert_eq!(ExportState::load(&file).format, Format::Markdown);
    assert!(ExportState::load(&file).mask_secrets, "on the first time");
    assert!(
        !ExportState::load(&file).mask_identity,
        "off the first time"
    );
    let state = ExportState {
        format: Format::Png,
        mask_secrets: false,
        mask_identity: true,
    };
    state.save(&file).unwrap();
    assert_eq!(ExportState::load(&file), state);
    // A file written before the masking.
    std::fs::write(&file, r#"{"format":"png"}"#).unwrap();
    let old = ExportState::load(&file);
    assert_eq!(
        (old.format, old.mask_secrets, old.mask_identity),
        (Format::Png, true, false)
    );
    std::fs::write(&file, "nonsense").unwrap();
    assert_eq!(ExportState::load(&file).format, Format::Markdown);
    let _ = std::fs::remove_dir_all(&dir);
}
