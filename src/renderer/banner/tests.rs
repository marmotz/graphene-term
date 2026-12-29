use std::path::PathBuf;

use super::*;
use crate::config::{ConfigErrorKind, NotPrivateReason};

/// An unknown key `path` at `line` of `config.toml`.
fn error(line: usize, path: &str) -> ConfigError {
    ConfigError {
        file: PathBuf::from("/home/me/.config/graphene/config.toml"),
        line: Some(line),
        key: None,
        kind: ConfigErrorKind::UnknownKey,
        detail: Box::new(crate::i18n::ConfigMsg::UnknownKey(path.to_owned())),
    }
}

const CELL: CellSize = CellSize {
    width: 10.0,
    height: 20.0,
};

/// Every character as wide as a cell.
fn cells(text: &str) -> f32 {
    text.chars().count() as f32 * CELL.width
}

#[test]
fn no_error_gives_no_banner() {
    assert_eq!(Banner::config_errors(&[], Lang::EnUs), None);
}

#[test]
fn one_error_is_shown_as_is() {
    let banner = Banner::config_errors(&[error(12, "font.sise")], Lang::EnUs).unwrap();
    assert_eq!(
        banner.text,
        "config.toml:12: unknown key `font.sise`, ignored"
    );
    let banner = Banner::config_errors(&[error(12, "font.sise")], Lang::Fr).unwrap();
    assert_eq!(
        banner.text,
        "config.toml:12: clé inconnue `font.sise`, ignorée"
    );
}

/// An invalid value of `config.toml`.
fn invalid_value() -> ConfigError {
    ConfigError {
        kind: ConfigErrorKind::InvalidValue,
        ..error(3, "font.size")
    }
}

#[test]
fn unknown_keys_only_give_a_neutral_banner_with_its_actions() {
    let banner = Banner::config_errors(&[error(2, "a"), error(5, "b")], Lang::EnUs).unwrap();
    assert_eq!(banner.tone, BannerTone::Info);
    assert_eq!(banner.actions, vec!["View", "×"]);
    let banner = Banner::config_errors(&[error(2, "a")], Lang::Fr).unwrap();
    assert_eq!(banner.actions, vec!["Voir", "×"]);
}

#[test]
fn any_other_error_keeps_the_error_banner_without_action() {
    for kind in [
        ConfigErrorKind::InvalidValue,
        ConfigErrorKind::Syntax,
        ConfigErrorKind::Read,
        ConfigErrorKind::Write,
    ] {
        let other = ConfigError {
            kind,
            ..error(3, "x")
        };
        for errors in [vec![other.clone()], vec![error(2, "a"), other.clone()]] {
            let banner = Banner::config_errors(&errors, Lang::EnUs).unwrap();
            assert_eq!(banner.tone, BannerTone::Error, "{kind:?}");
            assert!(banner.actions.is_empty());
            assert!(!banner.text.to_string().contains("ignored"));
        }
    }
}

#[test]
fn an_unknown_key_of_a_layout_keeps_the_error_banner() {
    let layout = ConfigError {
        file: PathBuf::from("/home/me/.config/graphene/layouts/work.toml"),
        ..error(2, "a")
    };
    let banner = Banner::config_errors(&[layout], Lang::EnUs).unwrap();
    assert_eq!(banner.tone, BannerTone::Error);
    assert!(banner.actions.is_empty());
}

#[test]
fn a_click_on_the_error_banner_closes_it_anywhere() {
    let banner = Banner::config_errors(&[invalid_value()], Lang::EnUs).unwrap();
    assert_eq!(
        banner.config_press(BannerHit::Body),
        Some(ConfigAction::Close)
    );
}

#[test]
fn only_the_actions_of_the_neutral_banner_take_a_click() {
    let banner = Banner::config_errors(&[error(2, "a")], Lang::EnUs).unwrap();
    let layout = BannerLayout::new(&banner, CELL, 2000.0, cells);
    let click = |index: usize| {
        let target = &layout.actions[index];
        banner.config_press(layout.hit(target.x + 1.0, 1.0).unwrap())
    };
    assert_eq!(click(0), Some(ConfigAction::View));
    assert_eq!(click(1), Some(ConfigAction::Close));
    assert_eq!(banner.config_press(BannerHit::Body), None);
    assert_eq!(banner.config_press(BannerHit::Action(2)), None);
}

#[test]
fn the_tone_picks_the_colors_of_the_theme() {
    let (palette, _) = crate::theme::load("graphene-night", None);
    let ui = &palette.ui;
    assert_eq!(
        BannerTone::Error.colors(ui),
        (ui.banner_background, ui.banner_text)
    );
    assert_eq!(
        BannerTone::Info.colors(ui),
        (ui.palette_background, ui.palette_text)
    );
}

#[test]
fn several_errors_show_the_first_and_a_count() {
    let errors = [error(2, "a"), error(5, "b"), error(9, "c")];
    let banner = Banner::config_errors(&errors, Lang::EnUs).unwrap();
    assert_eq!(
        banner.text,
        "config.toml:2: unknown key `a`, ignored (+2 more)"
    );
    let banner = Banner::config_errors(&errors, Lang::Fr).unwrap();
    assert_eq!(
        banner.text,
        "config.toml:2: clé inconnue `a`, ignorée (+2 autres)"
    );
    let banner = Banner::config_errors(&errors[..2], Lang::Fr).unwrap();
    assert_eq!(
        banner.text,
        "config.toml:2: clé inconnue `a`, ignorée (+1 autre)"
    );
}

fn release(tag: &str) -> Release {
    Release {
        tag: tag.to_owned(),
        url: format!("https://github.com/marmotz/graphene-term/releases/tag/{tag}"),
    }
}

#[test]
fn update_banner_text_and_actions() {
    let banner = Banner::update(&release("v0.2.0"), Lang::EnUs);
    assert_eq!(banner.text, "Graphene v0.2.0 is available");
    assert_eq!(
        banner.actions,
        vec!["Open release", "Ignore this version", "×"]
    );
    let banner = Banner::update(&release("v0.2.0"), Lang::Fr);
    assert_eq!(banner.text, "Graphene v0.2.0 est disponible");
    assert_eq!(banner.actions[1], "Ignorer cette version");
}

#[test]
fn update_banner_shows_the_reported_release() {
    let mut banner = UpdateBanner::default();
    assert_eq!(banner.visible(), None);
    banner.set(Some(release("v0.2.0")));
    assert_eq!(banner.visible(), Some(&release("v0.2.0")));
    banner.set(None);
    assert_eq!(banner.visible(), None);
}

#[test]
fn the_banners_stack_in_priority_order() {
    let config = Banner::config_errors(&[error(2, "a")], Lang::EnUs).unwrap();
    let mut update = UpdateBanner::default();
    update.set(Some(release("v0.7.0")));
    let restart = installed("0.6.0");
    let all = Shown::all(
        Some(&config),
        None,
        None,
        None,
        true,
        None,
        &restart,
        &update,
        Lang::EnUs,
    );
    assert_eq!(
        all,
        vec![
            Shown::Config(config.clone()),
            Shown::Local(Banner::local_programs(Lang::EnUs, None)),
            Shown::Restart(Banner::restart(&Version::new(0, 6, 0), Lang::EnUs)),
            Shown::Update(Banner::update(&release("v0.7.0"), Lang::EnUs)),
        ]
    );
    // Each one goes when its cause does.
    let all = Shown::all(
        None,
        None,
        None,
        None,
        false,
        None,
        &RestartBanner::default(),
        &update,
        Lang::EnUs,
    );
    assert_eq!(
        all,
        vec![Shown::Update(Banner::update(
            &release("v0.7.0"),
            Lang::EnUs
        ))]
    );
    assert!(
        Shown::all(
            None,
            None,
            None,
            None,
            false,
            None,
            &RestartBanner::default(),
            &UpdateBanner::default(),
            Lang::EnUs
        )
        .is_empty()
    );
}

#[test]
fn the_local_programs_banner_text_and_actions() {
    let local = Banner::local_programs(Lang::EnUs, None);
    assert_eq!(
        local.text,
        "Programs in this window will stop when it closes"
    );
    assert_eq!(local.actions, vec![UiText::symbol(CLOSE_SYMBOL)]);
    assert_eq!(
        Banner::local_programs(Lang::Fr, None).text,
        "Les programmes de cette fenêtre s'arrêteront à sa fermeture"
    );
}

fn installed(version: &str) -> RestartBanner {
    let mut banner = RestartBanner::default();
    banner.set(Some(Version::parse(version).unwrap()));
    banner
}

#[test]
fn a_host_without_blocks_is_named_after_the_configuration_errors() {
    let config = Banner::config_errors(&[error(1, "a.toml")], Lang::EnUs);
    let ssh = SshUnsupported {
        host: "me@prod".into(),
        reason: "shell sh".into(),
    };
    let shown = Shown::all(
        config.as_ref(),
        None,
        Some(&ssh),
        Some(&Some("3.1c".to_owned())),
        true,
        None,
        &RestartBanner::default(),
        &UpdateBanner::default(),
        Lang::EnUs,
    );
    assert!(matches!(
        shown.as_slice(),
        [
            Shown::Config(_),
            Shown::Ssh(_),
            Shown::Tmux(_),
            Shown::Local(_)
        ]
    ));
    assert_eq!(
        shown[1].banner().text,
        "Command blocks unavailable on me@prod: shell sh is not supported"
    );
    assert_eq!(shown[1].banner().actions, vec!["×"]);
}

#[test]
fn a_tmux_too_old_is_named_with_the_version_it_needs() {
    let text = |version| Banner::tmux_too_old(version, Lang::EnUs).text;
    assert_eq!(
        text(Some("3.1c")),
        "tmux 3.1c is too old for tmux -CC: version 3.2 or newer is required"
    );
    assert!(text(None).starts_with("The version of tmux cannot be read"));
}

#[test]
fn every_reason_of_an_unsupported_host_has_its_text() {
    let text = |reason: &str| Banner::ssh_unsupported("me@prod", reason, Lang::Fr).text;
    for (reason, end) in [
        ("shell ash", "shell ash non pris en charge"),
        ("base64", "base64 est absent"),
        ("write", "les scripts n’ont pas pu être écrits"),
        ("package", "scripts d’intégration invalides"),
    ] {
        assert_eq!(
            text(reason).to_string(),
            format!("Blocs indisponibles sur me@prod : {end}")
        );
    }
}

#[test]
fn restart_banner_text_and_actions() {
    let version = Version::new(0, 6, 0);
    let banner = Banner::restart(&version, Lang::EnUs);
    assert_eq!(banner.text, "Graphene 0.6.0 is installed");
    assert_eq!(banner.actions, vec!["Restart", "×"]);
    let banner = Banner::restart(&version, Lang::Fr);
    assert_eq!(banner.text, "Graphene 0.6.0 est installé");
    assert_eq!(banner.actions, vec!["Redémarrer", "×"]);
}

#[test]
fn the_update_banner_follows_the_installed_version() {
    let mut restart = installed("0.7.0");
    let mut update = UpdateBanner::default();
    let all = |restart: &RestartBanner, update: &UpdateBanner| {
        Shown::all(
            None,
            None,
            None,
            None,
            false,
            None,
            restart,
            update,
            Lang::EnUs,
        )
    };
    let kinds = |shown: Vec<Shown>| -> Vec<&'static str> {
        shown
            .iter()
            .map(|shown| match shown {
                Shown::Config(_) => "config",
                Shown::Refused(_) => "refused",
                Shown::Ssh(_) => "ssh",
                Shown::Tmux(_) => "tmux",
                Shown::Local(_) => "local",
                Shown::Restart(_) => "restart",
                Shown::Update(_) => "update",
            })
            .collect()
    };
    // The release is the installed version: the restart banner alone.
    update.set(Some(release("v0.7.0")));
    assert_eq!(kinds(all(&restart, &update)), ["restart"]);
    // The release is older than the installed version: still the restart banner alone.
    update.set(Some(release("v0.6.5")));
    assert_eq!(kinds(all(&restart, &update)), ["restart"]);
    // The release is newer than the installed version: both, restart first.
    update.set(Some(release("v0.7.1")));
    assert_eq!(kinds(all(&restart, &update)), ["restart", "update"]);
    // Closing the restart banner does not bring back an installed release.
    update.set(Some(release("v0.7.0")));
    assert!(!restart.press(1));
    assert!(all(&restart, &update).is_empty());
    // Without a newer version installed, the release shows alone.
    restart.set(None);
    assert_eq!(kinds(all(&restart, &update)), ["update"]);
}

#[test]
fn closing_the_restart_banner_hides_it_until_a_newer_version() {
    let mut banner = installed("0.6.0");
    assert!(!banner.press(1));
    assert_eq!(banner.visible(), None);
    assert!(!banner.press(0));
    banner.set(Some(Version::new(0, 6, 0)));
    assert_eq!(banner.visible(), None);
    banner.set(Some(Version::new(0, 6, 1)));
    assert_eq!(banner.visible(), Some(&Version::new(0, 6, 1)));
    // An older version put back withdraws it.
    banner.set(None);
    assert_eq!(banner.visible(), None);
}

#[test]
fn restarting_keeps_the_banner_until_the_window_ends() {
    let mut banner = installed("0.6.0");
    assert!(banner.press(0));
    assert_eq!(banner.visible(), Some(&Version::new(0, 6, 0)));
    assert!(!banner.press(2));
    assert!(!RestartBanner::default().press(0));
}

#[test]
fn the_restart_banner_targets_stay_in_a_narrow_window() {
    let banner = Banner::restart(&Version::new(0, 6, 0), Lang::EnUs);
    for width in [2000.0, 300.0] {
        let layout = BannerLayout::new(&banner, CELL, width, cells);
        assert_eq!(layout.texts[1].text, "Restart");
        assert_eq!(layout.texts[2].text, CLOSE_SYMBOL);
        assert_eq!(layout.actions.len(), RestartAction::ALL.len());
        for (index, target) in layout.actions.iter().enumerate() {
            assert!(target.x + target.width <= width);
            let (x, y) = (target.x + target.width / 2.0, target.y + 1.0);
            assert_eq!(layout.hit(x, y), Some(BannerHit::Action(index)));
        }
    }
}

fn refusal(dir: &str, reason: NotPrivateReason) -> NotPrivateDir {
    NotPrivateDir {
        dir: PathBuf::from(dir),
        reason,
    }
}

#[test]
fn the_local_programs_banner_names_the_refused_folder_and_the_reason() {
    let text = |lang, reason| {
        Banner::local_programs(lang, Some(&refusal("/tmp/graphene-1000", reason)))
            .text
            .to_string()
    };
    assert_eq!(
        text(Lang::EnUs, NotPrivateReason::Symlink),
        "Programs will stop with this window, symbolic link refused: /tmp/graphene-1000"
    );
    assert_eq!(
        text(Lang::EnUs, NotPrivateReason::NotADirectory),
        "Programs will stop with this window, not a folder: /tmp/graphene-1000"
    );
    assert_eq!(
        text(Lang::EnUs, NotPrivateReason::OtherOwner),
        "Programs will stop with this window, folder of another user refused: \
             /tmp/graphene-1000"
    );
    assert_eq!(
        text(Lang::Fr, NotPrivateReason::Symlink),
        "Les programmes s'arrêteront avec cette fenêtre, lien symbolique refusé : \
             /tmp/graphene-1000"
    );
}

#[test]
fn the_refusal_shows_in_the_local_programs_banner_only() {
    let refused = refusal("/tmp/graphene-1000", NotPrivateReason::OtherOwner);
    let update = UpdateBanner::default();
    let banner = Banner::local_programs(Lang::EnUs, Some(&refused));
    assert_eq!(banner.actions, vec![UiText::symbol(CLOSE_SYMBOL)]);
    let all = |config, local| {
        Shown::all(
            config,
            None,
            None,
            None,
            local,
            Some(&refused),
            &RestartBanner::default(),
            &update,
            Lang::EnUs,
        )
    };
    assert_eq!(all(None, true), vec![Shown::Local(banner)]);
    // Closed by the user.
    assert!(all(None, false).is_empty());
    let config = Banner::config_errors(&[error(2, "a")], Lang::EnUs).unwrap();
    assert_eq!(all(Some(&config), true).len(), 2);
}

#[test]
fn a_long_path_is_cut_and_keeps_the_close_target_in_a_narrow_window() {
    let refused = refusal(
        "/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T/graphene-501",
        NotPrivateReason::Symlink,
    );
    let banner = Banner::local_programs(Lang::EnUs, Some(&refused));
    let layout = BannerLayout::new(&banner, CELL, 800.0, cells);
    let message = &layout.texts[0].text;
    assert!(
        message.starts_with("Programs will stop with this window, symbolic link refused: /var/"),
        "{message}"
    );
    assert!(message.ends_with('…'), "{message}");
    let close = layout.actions[0];
    assert_eq!(close.x + close.width, 800.0);
    assert!(layout.texts[0].x + message.chars().count() as f32 * CELL.width <= close.x);
    assert_eq!(layout.hit(795.0, 10.0), Some(BannerHit::Action(0)));
    // The whole text is back as soon as it fits.
    let wide = BannerLayout::new(&banner, CELL, 2000.0, cells);
    assert_eq!(wide.texts[0].text, banner.text.to_string());
    // Even without any room for the message, the action stays.
    let tiny = BannerLayout::new(&banner, CELL, 60.0, cells);
    assert_eq!(tiny.texts[0].text, "");
    assert_eq!(tiny.texts[1].x, 40.0);
}

#[test]
fn open_keeps_the_banner() {
    let mut banner = UpdateBanner::default();
    banner.set(Some(release("v0.2.0")));
    assert_eq!(
        banner.press(0),
        Some(UpdateEffect::Open(release("v0.2.0").url))
    );
    assert_eq!(banner.visible(), Some(&release("v0.2.0")));
}

#[test]
fn ignore_hides_the_banner_and_reports_the_tag() {
    let mut banner = UpdateBanner::default();
    banner.set(Some(release("v0.2.0")));
    assert_eq!(
        banner.press(1),
        Some(UpdateEffect::Ignore("v0.2.0".to_owned()))
    );
    assert_eq!(banner.visible(), None);
    // A newer release reported later shows again.
    banner.set(Some(release("v0.3.0")));
    assert_eq!(banner.visible(), Some(&release("v0.3.0")));
}

#[test]
fn close_hides_until_a_newer_release() {
    let mut banner = UpdateBanner::default();
    banner.set(Some(release("v0.2.0-dev.20261112093000")));
    assert_eq!(banner.press(2), None);
    assert_eq!(banner.visible(), None);
    // The same release reported again stays hidden.
    banner.set(Some(release("v0.2.0-dev.20261112093000")));
    assert_eq!(banner.visible(), None);
    // A newer one shows the banner again.
    banner.set(Some(release("v0.2.0-dev.20261113093000")));
    assert_eq!(
        banner.visible(),
        Some(&release("v0.2.0-dev.20261113093000"))
    );
}

#[test]
fn press_without_visible_release_or_out_of_range_does_nothing() {
    let mut banner = UpdateBanner::default();
    assert_eq!(banner.press(0), None);
    banner.set(Some(release("v0.2.0")));
    assert_eq!(banner.press(3), None);
    assert_eq!(banner.visible(), Some(&release("v0.2.0")));
}

#[test]
fn update_banner_targets_are_hit_tested() {
    let banner = Banner::update(&release("v0.2.0"), Lang::EnUs);
    let layout = BannerLayout::new(&banner, CELL, 2000.0, cells);
    for (index, target) in layout.actions.iter().enumerate() {
        let (x, y) = (target.x + target.width / 2.0, target.y + 1.0);
        assert_eq!(layout.hit(x, y), Some(BannerHit::Action(index)));
    }
    assert_eq!(layout.actions.len(), UpdateAction::ALL.len());
    assert_eq!(layout.hit(25.0, 10.0), Some(BannerHit::Body));
}

#[test]
fn the_local_programs_banner_places_its_close_target_after_the_text() {
    let banner = Banner::local_programs(Lang::EnUs, None);
    let layout = BannerLayout::new(&banner, CELL, 2000.0, cells);
    assert_eq!(layout.texts.len(), 2);
    assert_eq!(layout.texts[1].text, CLOSE_SYMBOL);
    assert_eq!(layout.actions.len(), 1);
    let close = layout.actions[0];
    assert!(close.x > layout.texts[0].x);
    assert_eq!(
        layout.hit(close.x + close.width / 2.0, close.y + 1.0),
        Some(BannerHit::Action(0))
    );
    assert_eq!(layout.hit(25.0, 10.0), Some(BannerHit::Body));
}

#[test]
fn layout_spans_the_window_top() {
    let banner = Banner {
        text: UiText::user("hello"),
        actions: Vec::new(),
        tone: BannerTone::Error,
    };
    let layout = BannerLayout::new(&banner, CELL, 800.0, cells);
    assert_eq!(
        layout.rect,
        PixelRect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 30.0,
        }
    );
    assert_eq!(
        layout.texts,
        vec![PlacedText {
            x: 20.0,
            y: 5.0,
            text: "hello".into(),
        }]
    );
    assert!(layout.actions.is_empty());
}

#[test]
fn actions_follow_the_text() {
    let banner = Banner {
        text: UiText::user("abc"),
        actions: vec![UiText::user("open"), UiText::user("x")],
        tone: BannerTone::Error,
    };
    let layout = BannerLayout::new(&banner, CELL, 800.0, cells);
    // Text from 20 to 50, then a 20 px gap before each action.
    let xs: Vec<f32> = layout.texts.iter().map(|t| t.x).collect();
    assert_eq!(xs, vec![20.0, 70.0, 130.0]);
    assert_eq!(layout.actions[0].x, 60.0);
    assert_eq!(layout.actions[0].width, 60.0);
    assert_eq!(layout.actions[1].x, 120.0);
    assert_eq!(layout.actions[1].width, 30.0);
}

#[test]
fn stacked_banners_sit_one_under_the_other() {
    let first = Banner {
        text: UiText::user("abc"),
        actions: vec![UiText::user("open"), UiText::user("x")],
        tone: BannerTone::Error,
    };
    let second = Banner {
        text: UiText::user("def"),
        actions: vec![UiText::user("x")],
        tone: BannerTone::Error,
    };
    let height = BannerLayout::height(CELL);
    assert_eq!(height, 30.0);
    let layouts = BannerLayout::stack(&[first.clone(), second.clone()], CELL, 800.0, cells);
    assert_eq!(layouts.len(), 2);
    assert_eq!(layouts[0], BannerLayout::new(&first, CELL, 800.0, cells));
    assert_eq!(
        layouts[1],
        BannerLayout::new(&second, CELL, 800.0, cells).shifted(height)
    );
    // The second one starts where the first ends, texts and targets included.
    assert_eq!(layouts[1].rect.y, height);
    assert!(layouts[1].texts.iter().all(|text| text.y > height));
    assert!(layouts[1].actions.iter().all(|target| target.y == height));
    // A click lands on one banner only.
    assert_eq!(layouts[0].hit(30.0, height + 5.0), None);
    assert_eq!(layouts[1].hit(30.0, height + 5.0), Some(BannerHit::Body));
    assert_eq!(layouts[1].hit(30.0, 5.0), None);
    let target = &layouts[1].actions[0];
    assert_eq!(
        layouts[1].hit(target.x + 1.0, target.y + 1.0),
        Some(BannerHit::Action(0))
    );
    // The panes make room for all of them.
    assert_eq!(BannerLayout::stack_height(0, CELL), 0.0);
    assert_eq!(BannerLayout::stack_height(4, CELL), 4.0 * height);
    let window = Rect::from_size(800, 600);
    assert_eq!(
        below_banner(window, BannerLayout::stack_height(2, CELL)).y,
        2.0 * height
    );
}

#[test]
fn hit_testing() {
    let banner = Banner {
        text: UiText::user("abc"),
        actions: vec![UiText::user("open"), UiText::user("x")],
        tone: BannerTone::Error,
    };
    let layout = BannerLayout::new(&banner, CELL, 800.0, cells);
    assert_eq!(layout.hit(30.0, 10.0), Some(BannerHit::Body));
    assert_eq!(layout.hit(75.0, 10.0), Some(BannerHit::Action(0)));
    assert_eq!(layout.hit(135.0, 29.0), Some(BannerHit::Action(1)));
    assert_eq!(layout.hit(500.0, 0.0), Some(BannerHit::Body));
    assert_eq!(layout.hit(30.0, 30.0), None);
}

#[test]
fn layout_height_does_not_depend_on_the_text() {
    let short = Banner {
        text: UiText::user("a"),
        actions: Vec::new(),
        tone: BannerTone::Error,
    };
    let long = Banner::update(&release("v0.2.0"), Lang::EnUs);
    let height = BannerLayout::height(CELL);
    assert_eq!(height, 30.0);
    assert_eq!(
        BannerLayout::new(&short, CELL, 800.0, cells).rect.height,
        height
    );
    assert_eq!(
        BannerLayout::new(&long, CELL, 800.0, cells).rect.height,
        height
    );
}

fn window() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    }
}

#[test]
fn no_banner_keeps_the_window() {
    assert_eq!(below_banner(window(), 0.0), window());
}

#[test]
fn the_banner_strip_is_removed_from_the_top() {
    assert_eq!(
        below_banner(window(), 30.0),
        Rect {
            x: 0.0,
            y: 30.0,
            width: 800.0,
            height: 570.0,
        }
    );
}

#[test]
fn a_banner_taller_than_the_window_leaves_an_empty_area() {
    let area = below_banner(window(), 900.0);
    assert_eq!(area.y, 600.0);
    assert_eq!(area.height, 0.0);
}

#[test]
fn a_refused_text_is_shown_after_the_configuration_errors() {
    let config = Banner::config_errors(&[error(1, "a.toml")], Lang::EnUs);
    let ssh = SshUnsupported {
        host: "me@prod".into(),
        reason: "shell sh".into(),
    };
    let shown = Shown::all(
        config.as_ref(),
        Some("echo <U+202E>hi"),
        Some(&ssh),
        None,
        false,
        None,
        &RestartBanner::default(),
        &UpdateBanner::default(),
        Lang::EnUs,
    );
    assert!(matches!(
        shown.as_slice(),
        [Shown::Config(_), Shown::Refused(_), Shown::Ssh(_)]
    ));
    let banner = shown[1].banner();
    assert_eq!(
        banner.text,
        "Not inserted, hidden characters: echo <U+202E>hi"
    );
    assert_eq!(banner.actions, vec![UiText::symbol(CLOSE_SYMBOL)]);
    assert_eq!(banner.tone, BannerTone::Error);
}

#[test]
fn the_refused_text_banner_shows_the_marker_and_closes_in_a_narrow_window() {
    let text = format!("{}\u{202E}{}", "a".repeat(100), "b".repeat(100));
    let banner = Banner::hidden_characters(&crate::input::hidden::excerpt(&text), Lang::EnUs);
    let width = 80.0 * CELL.width;
    let layout = BannerLayout::new(&banner, CELL, width, cells);
    assert!(layout.texts[0].text.contains("<U+202E>"));
    let close = layout.actions[0];
    assert!(close.x + close.width <= width);
    assert_eq!(
        layout.hit(close.x + close.width / 2.0, close.y + 1.0),
        Some(BannerHit::Action(0))
    );
}

#[test]
fn the_targets_follow_the_measured_widths() {
    let banner = Banner {
        text: UiText::user("abc"),
        actions: vec![UiText::user("open")],
        tone: BannerTone::Error,
    };
    let layout = BannerLayout::new(&banner, CELL, 800.0, |text| {
        text.chars().count() as f32 * 7.0
    });
    assert_eq!(
        layout.texts[1].x,
        CELL.width * 2.0 + 21.0 + CELL.width * 2.0
    );
    assert_eq!(layout.actions[0].width, 28.0 + CELL.width * 2.0);
}
