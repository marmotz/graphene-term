use super::*;
use crate::config::Config;
use crate::settings::model::{LoadErrors, Value};
use crate::theme::appearance::Appearance;

fn model(text: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
}

fn row<K: ListKind + Default>(text: &str) -> EntryRow<K> {
    EntryRow::from_item(&text.to_owned())
}

fn refused(reason: SettingsMsg) -> Result<String, Msg> {
    Err(Msg::Settings(reason))
}

#[test]
fn a_host_is_written_as_user_at_host() {
    assert_eq!(row::<Hosts>(" me@box ").parse(), Ok("me@box".to_owned()));
    for text in ["box", "@box", "me@", "me @box"] {
        assert_eq!(
            row::<Hosts>(text).parse(),
            refused(SettingsMsg::HistoryHostInvalid),
            "{text}"
        );
    }
}

#[test]
fn a_directory_is_a_full_path_or_starts_at_home() {
    for text in ["/srv", "~", "~/private"] {
        assert_eq!(row::<Directories>(text).parse(), Ok(text.to_owned()));
    }
    for text in ["private", "./private", "~me/private"] {
        assert_eq!(
            row::<Directories>(text).parse(),
            refused(SettingsMsg::HistoryDirectoryInvalid),
            "{text}"
        );
    }
}

#[test]
fn any_command_pattern_is_written() {
    assert_eq!(row::<Commands>("ssh *").parse(), Ok("ssh *".to_owned()));
}

#[test]
fn each_list_writes_its_key_and_an_empty_one_removes_it() {
    let model = model("[history]\nhosts = [\"me@box\"]\n");
    let path = |key: &str| vec!["history".to_owned(), key.to_owned()];

    for (list, key) in [
        (HistoryList::Hosts, "hosts"),
        (HistoryList::Commands, "exclude_commands"),
        (HistoryList::Directories, "exclude_directories"),
    ] {
        let entries = vec!["new".to_owned()];
        assert_eq!(
            model.set_history_list(list, &entries),
            Some(Change::Set(path(key), Value::List(entries.clone())))
        );
    }
    assert_eq!(
        model.set_history_list(HistoryList::Hosts, &["me@box".to_owned()]),
        None
    );
    assert_eq!(
        model.set_history_list(HistoryList::Hosts, &[]),
        Some(Change::Remove(path("hosts")))
    );
}
