use super::*;
use crate::config::Config;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-on-close-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_remembered_close_answer_is_written_to_the_configuration() {
    let dir = temp_dir("write");
    let file = dir.join("config.toml");
    std::fs::write(&file, "# mine\n[window]\nwidth = 700\n").unwrap();
    write_on_close(&file, OnClose::Keep).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# mine\n[window]\nwidth = 700\n"),
        "{text}"
    );
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(config.window.on_close, OnClose::Keep);
    assert_eq!(config.window.width, 700);

    write_on_close(&file, OnClose::Stop).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("on_close").count(), 1, "{text}");
    let (config, _) = Config::parse(&text, &Config::default(), &file);
    assert_eq!(config.window.on_close, OnClose::Stop);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_configuration_starts_from_the_default_file() {
    let dir = temp_dir("missing");
    let file = dir.join("config.toml");
    write_on_close(&file, OnClose::Stop).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(config.window.on_close, OnClose::Stop);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn dont_ask_again_turns_the_paste_confirmation_off_in_the_file() {
    let dir = temp_dir("confirm-paste");
    let file = dir.join("config.toml");
    std::fs::write(&file, "# mine\n[window]\nwidth = 700\n").unwrap();
    write_confirm_paste(&file, false).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# mine\n[window]\nwidth = 700\n"),
        "{text}"
    );
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    assert!(!config.clipboard.confirm_paste);
    std::fs::remove_dir_all(&dir).unwrap();
}
