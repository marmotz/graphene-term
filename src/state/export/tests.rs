use super::*;

#[test]
fn the_last_format_is_read_back_and_markdown_comes_first() {
    let dir = std::env::temp_dir().join(format!("graphene-export-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join(EXPORT_FILE);
    assert_eq!(ExportState::load(&file).format, Format::Markdown);
    ExportState {
        format: Format::Png,
    }
    .save(&file)
    .unwrap();
    assert_eq!(ExportState::load(&file).format, Format::Png);
    std::fs::write(&file, "nonsense").unwrap();
    assert_eq!(ExportState::load(&file).format, Format::Markdown);
    let _ = std::fs::remove_dir_all(&dir);
}
