use std::sync::Arc;

use super::*;
use crate::terminal::appearance::PaneFont;
use crate::theme::palette::Palette;
use crate::theme::tab_color::{NamedTabColor, TabColor};

fn appearance(tab_color: Option<TabColor>) -> Appearance {
    Appearance {
        palette: Arc::new(Palette::default()),
        font: PaneFont::default(),
        tab_color,
    }
}

#[test]
fn a_new_tab_color_alone_redraws_the_window() {
    let plain = appearance(None);
    let red = appearance(Some(TabColor::Named(NamedTabColor::Red)));
    assert_eq!(change(&plain, &red), Change::Redraw);
    assert_eq!(change(&red, &plain), Change::Redraw);
    assert_eq!(change(&red, &red.clone()), Change::None);
}

#[test]
fn a_program_with_another_icon_redraws_the_window() {
    let run = |command: &str| RuleContext {
        command: Some(command.to_owned()),
        ..RuleContext::default()
    };
    assert_eq!(icon_change(Some(&run("zsh")), &run("vim")), Change::Redraw);
    assert_eq!(icon_change(None, &run("vim")), Change::Redraw);
    assert_eq!(icon_change(Some(&run("vim")), &run("nvim")), Change::None);
    // A pane not read yet shows the shell already.
    assert_eq!(icon_change(None, &run("zsh")), Change::None);
}
