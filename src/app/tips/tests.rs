use crate::input::platform::Platform;
use std::collections::BTreeMap;

use super::*;
use crate::i18n::LANGS;

fn keys(config: &[(&str, &str)]) -> Keybindings {
    let config: BTreeMap<String, String> = config
        .iter()
        .map(|&(key, action)| (key.to_owned(), action.to_owned()))
        .collect();
    Keybindings::for_platform(Platform::Linux, &config, &Default::default())
}

#[test]
fn every_tip_has_its_texts_and_its_shortcuts_in_every_language() {
    let keys = keys(&[]);
    for lang in LANGS {
        for tip in Tip::ALL {
            let content = tip_content(tip, lang, &keys);
            for text in [&content.badge, &content.title, &content.text] {
                assert!(
                    !text.is_empty() && !text.contains("tip-"),
                    "{lang:?} {tip:?}"
                );
            }
            assert_eq!(content.rows.len(), tip.actions().len());
            for row in &content.rows {
                assert!(!row.keys.is_empty(), "{lang:?} {tip:?} {row:?}");
            }
        }
    }
}

#[test]
fn the_tip_shows_the_shortcuts_set_now() {
    let default = tip_content(Tip::CreateSplit, Lang::EnUs, &keys(&[]));
    assert_eq!(default.rows[0].keys, ["Ctrl", "Shift", "E"]);
    let remapped = tip_content(
        Tip::CreateSplit,
        Lang::EnUs,
        &keys(&[("Ctrl+Shift+E", "none"), ("Alt+R", "split_right")]),
    );
    assert_eq!(remapped.rows[0].keys, ["Alt", "R"]);
    assert_eq!(remapped.rows[0].note, None);
}

#[test]
fn an_action_without_shortcut_points_to_the_palette() {
    let content = tip_content(Tip::Search, Lang::Fr, &keys(&[("Ctrl+Shift+F", "none")]));
    assert_eq!(content.rows[0].note.as_deref(), Some("Palette"));
    assert_eq!(content.rows[0].keys, ["Ctrl", "Shift", "P"]);
}
