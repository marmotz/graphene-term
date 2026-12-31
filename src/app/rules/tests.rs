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
    assert_eq!(change(&plain, &red), Change::Colors);
    assert_eq!(change(&red, &plain), Change::Colors);
    assert_eq!(change(&red, &red.clone()), Change::None);
}
