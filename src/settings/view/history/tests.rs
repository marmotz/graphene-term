use egui::{Pos2, Rect, Shape, Vec2};

use super::*;
use crate::config::Config;
use crate::i18n::{SettingsField, SettingsGroup, SettingsSection};
use crate::settings::model::{Change, LoadErrors};
use crate::theme::appearance::Appearance;

fn model(text: &str, status: Status) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/config.toml");
    let (config, errors) = Config::parse(text, &Config::default(), &file);
    assert!(errors.is_empty(), "{errors:?}");
    let mut model = SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK);
    model.set_history(status);
    model
}

fn status(state: State, size: u64) -> Status {
    Status {
        state,
        size,
        waiting: 0,
    }
}

fn text(msg: SettingsMsg) -> String {
    i18n::text(Lang::EnUs, &Msg::Settings(msg)).into_string()
}

/// The history section on a screen, with its context.
struct Screen {
    ctx: egui::Context,
    view: View,
}

impl Screen {
    fn new() -> Self {
        let mut view = View::default();
        view.show_section(SettingsSection::History);
        Self {
            ctx: egui::Context::default(),
            view,
        }
    }

    fn pass(&mut self, model: &SettingsModel, events: Vec<egui::Event>) -> Drawn {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 900.0))),
            events,
            ..Default::default()
        };
        let mut edits = Default::default();
        let mut output = self.ctx.run_ui(input, |ui| {
            edits = self.view.show(ui, Lang::EnUs, model);
        });
        output.textures_delta.clear();
        let texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
        Drawn { texts, edits }
    }

    fn draw(&mut self, model: &SettingsModel) -> Drawn {
        self.pass(model, Vec::new());
        self.pass(model, Vec::new())
    }

    /// Clicks on the control labelled `label`; returns what the clicks ask.
    fn click(&mut self, model: &SettingsModel, label: &str) -> super::super::Edits {
        let pos = self.draw(model).rect(label).center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.pass(model, vec![egui::Event::PointerMoved(pos), button(true)]);
        self.pass(model, vec![button(false)]).edits
    }
}

struct Drawn {
    texts: Vec<(String, Rect)>,
    edits: super::super::Edits,
}

impl Drawn {
    fn shows(&self, wanted: &str) -> bool {
        self.texts.iter().any(|(text, _)| text == wanted)
    }

    fn rect(&self, wanted: &str) -> Rect {
        self.texts
            .iter()
            .rfind(|(text, _)| text == wanted)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("no {wanted:?} text in {:?}", self.texts))
    }
}

#[test]
fn the_switch_heads_the_section_above_the_limits_and_the_state() {
    let model = model("", Status::default());

    let drawn = Screen::new().draw(&model);

    let field = |field| text(SettingsMsg::Field(field));
    let switch = drawn.rect(&field(SettingsField::HistoryEnabled));
    let size = drawn.rect(&field(SettingsField::HistoryMaxSizeMb));
    let age = drawn.rect(&field(SettingsField::HistoryMaxAgeDays));
    let state = drawn.rect(&text(SettingsMsg::HistoryStateOff));
    assert!(switch.bottom() < size.top());
    assert!(size.bottom() < age.top());
    assert!(age.bottom() < state.top());
    assert!(drawn.shows(&text(SettingsMsg::HistorySize { size: 0.0 })));
}

#[test]
fn the_switch_asks_to_turn_the_history_on() {
    let model = model("", Status::default());
    let label = text(SettingsMsg::Field(SettingsField::HistoryEnabled));

    let edits = Screen::new().click(&model, &label);

    let path = vec!["history".to_owned(), "enabled".to_owned()];
    assert_eq!(
        edits.changes,
        [Change::Set(path, crate::settings::model::Value::Bool(true))]
    );
}

#[test]
fn erasing_everything_asks_for_a_confirmation_first() {
    let model = model("", status(State::Off, 3 * 1024 * 1024));
    let mut screen = Screen::new();

    let edits = screen.click(&model, &text(SettingsMsg::HistoryEraseAsk));
    assert!(edits.history_ops.is_empty());
    let confirmation = screen.draw(&model);
    assert!(confirmation.shows(&text(SettingsMsg::HistoryEraseConfirm)));

    let edits = screen.click(&model, &text(SettingsMsg::HistoryEraseCancel));
    assert!(edits.history_ops.is_empty());
    screen.click(&model, &text(SettingsMsg::HistoryEraseAsk));
    let edits = screen.click(&model, &text(SettingsMsg::HistoryEraseAll));

    assert_eq!(edits.history_ops, [HistoryOp::EraseAll]);
}

#[test]
fn escape_dismisses_the_confirmation() {
    let model = model("", status(State::Off, 1024));
    let mut screen = Screen::new();
    screen.click(&model, &text(SettingsMsg::HistoryEraseAsk));

    assert!(screen.view.escape());
    let drawn = screen.draw(&model);

    assert!(!drawn.shows(&text(SettingsMsg::HistoryEraseConfirm)));
}

#[test]
fn an_empty_history_has_nothing_to_erase() {
    let model = model("", Status::default());
    let mut screen = Screen::new();

    screen.click(&model, &text(SettingsMsg::HistoryEraseAsk));
    let drawn = screen.draw(&model);

    assert!(!drawn.shows(&text(SettingsMsg::HistoryEraseConfirm)));
}

#[test]
fn a_locked_keychain_offers_to_unlock_it() {
    let paused = Status {
        state: State::Paused,
        size: 0,
        waiting: 2,
    };
    let model = model("[history]\nenabled = true\n", paused);
    let mut screen = Screen::new();

    assert!(
        screen
            .draw(&model)
            .shows(&text(SettingsMsg::HistoryStatePaused { count: 2 }))
    );
    let edits = screen.click(&model, &text(SettingsMsg::HistoryUnlock));

    assert_eq!(edits.history_ops, [HistoryOp::Retry]);
}

#[test]
fn every_reason_is_told() {
    let problems = [
        (Problem::NoKeychain, SettingsMsg::HistoryNoKeychain),
        (Problem::Locked, SettingsMsg::HistoryLocked),
        (Problem::KeyMissing, SettingsMsg::HistoryKeyMissing),
        (
            Problem::Failed("disk full".to_owned()),
            SettingsMsg::HistoryFailed {
                detail: "disk full".to_owned(),
            },
        ),
    ];
    for (problem, message) in problems {
        let model = model("", status(State::Unavailable(problem), 0));
        let drawn = Screen::new().draw(&model);
        // A long reason may wrap: the galley keeps the whole text.
        assert!(drawn.shows(&text(message.clone())), "{message:?}");
        // While the history is off, its switch is what asks again.
        assert!(!drawn.shows(&text(SettingsMsg::HistoryRetry)));
    }
}

#[test]
fn an_unavailable_history_which_is_on_can_be_tried_again() {
    let unavailable = status(State::Unavailable(Problem::NoKeychain), 0);
    let model = model("[history]\nenabled = true\n", unavailable);

    let edits = Screen::new().click(&model, &text(SettingsMsg::HistoryRetry));

    assert_eq!(edits.history_ops, [HistoryOp::Retry]);
}

#[test]
fn the_size_is_given_in_mebibytes_to_one_decimal() {
    assert_eq!(mebibytes(0), 0.0);
    assert_eq!(mebibytes(1024 * 1024 * 3 / 2), 1.5);
    assert_eq!(mebibytes(123_456), 0.1);
}

const LISTS: &str = "[history]\nhosts = [\"me@box\"]\nexclude_commands = [\"ssh *\"]\n\
                     exclude_directories = [\"~/private\"]\n";

#[test]
fn the_lists_follow_the_state_each_in_its_box_with_its_entries() {
    let model = model(LISTS, Status::default());

    let drawn = Screen::new().draw(&model);

    let group = |group| text(SettingsMsg::SettingsGroup(group));
    let tops = [
        drawn.rect(&text(SettingsMsg::HistoryStateOff)),
        drawn.rect(&group(SettingsGroup::HistoryHosts)),
        drawn.rect(&text(SettingsMsg::HistoryHostsHint)),
        drawn.rect("me@box"),
        drawn.rect(&text(SettingsMsg::HistoryHostAdd)),
        drawn.rect(&group(SettingsGroup::HistoryCommands)),
        drawn.rect("ssh *"),
        drawn.rect(&text(SettingsMsg::HistoryCommandAdd)),
        drawn.rect(&group(SettingsGroup::HistoryDirectories)),
        drawn.rect("~/private"),
        drawn.rect(&text(SettingsMsg::HistoryDirectoryAdd)),
    ]
    .map(|rect| rect.top());
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(!drawn.shows(&text(SettingsMsg::HistoryHostsEmpty)));
}

#[test]
fn an_empty_list_says_what_it_means() {
    let model = model("", Status::default());

    let drawn = Screen::new().draw(&model);

    for message in [
        SettingsMsg::HistoryHostsEmpty,
        SettingsMsg::HistoryCommandsEmpty,
        SettingsMsg::HistoryDirectoriesEmpty,
    ] {
        assert!(drawn.shows(&text(message.clone())), "{message:?}");
    }
}

#[test]
fn removing_the_only_entry_of_a_list_removes_its_key() {
    let model = model("[history]\nhosts = [\"me@box\"]\n", Status::default());

    let edits = Screen::new().click(&model, "\u{00d7}");

    let path = vec!["history".to_owned(), "hosts".to_owned()];
    assert_eq!(edits.changes, [Change::Remove(path)]);
}

#[test]
fn an_added_entry_is_written_once_typed() {
    let model = model("", Status::default());
    let mut screen = Screen::new();
    let example = "ssh *";
    screen.click(&model, &text(SettingsMsg::HistoryCommandAdd));
    screen.click(&model, example);

    screen.pass(&model, vec![egui::Event::Text("vault *".to_owned())]);
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let edits = screen.pass(&model, vec![enter]).edits;

    let path = vec!["history".to_owned(), "exclude_commands".to_owned()];
    let entries = crate::settings::model::Value::List(vec!["vault *".to_owned()]);
    assert_eq!(edits.changes, [Change::Set(path, entries)]);
}

#[test]
fn an_entry_which_cannot_be_written_says_why() {
    let model = model(
        "[history]\nexclude_directories = [\"private\"]\n",
        Status::default(),
    );

    let drawn = Screen::new().draw(&model);

    assert!(drawn.shows(&text(SettingsMsg::HistoryDirectoryInvalid)));
}

#[test]
fn the_remove_button_ends_the_row_of_its_field_inside_the_box() {
    let model = model("[history]\nhosts = [\"me@box\"]\n", Status::default());

    let drawn = Screen::new().draw(&model);

    let entry = drawn.rect("me@box");
    let remove = drawn.rect("\u{00d7}");
    assert!((remove.center().y - entry.center().y).abs() < 3.0);
    // Far from the text: the field takes the width of the box.
    assert!(remove.left() - entry.left() > 300.0, "{entry:?} {remove:?}");
    assert!(
        remove.right() < entry.left() + 900.0,
        "{entry:?} {remove:?}"
    );
}
