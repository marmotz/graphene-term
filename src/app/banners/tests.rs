use semver::Version;

use super::{Banners, PressEffect};
use crate::config::{ConfigError, ConfigErrorKind};
use crate::i18n::{ConfigMsg, Lang};
use crate::renderer::banner::{
    Banner, BannerHit, RestartAction, Shown, SshUnsupported, UpdateAction,
};
use crate::update::Release;

const CLOSE: BannerHit = BannerHit::Action(0);

fn config_banner(kind: ConfigErrorKind) -> Banner {
    let error = ConfigError {
        file: "config.toml".into(),
        line: None,
        key: Some("key".to_owned()),
        kind,
        detail: Box::new(ConfigMsg::UnknownKey("key".to_owned())),
    };
    Banner::config_errors(&[error], Lang::EnUs).unwrap()
}

/// The first banner `banners` shows.
fn first(banners: &Banners) -> Shown {
    Shown::all(
        banners.config.as_ref(),
        banners.refused_text.as_deref(),
        banners.ssh_unsupported.as_ref(),
        banners.tmux_too_old.as_ref(),
        banners.local,
        banners.runtime_refusal.as_ref(),
        &banners.restart,
        &banners.update,
        Lang::EnUs,
    )
    .remove(0)
}

#[test]
fn view_closes_the_configuration_banner_and_asks_for_the_settings() {
    let banner = config_banner(ConfigErrorKind::UnknownKey);
    let mut banners = Banners {
        config: Some(banner.clone()),
        ..Banners::default()
    };

    assert_eq!(banners.press(first(&banners), BannerHit::Body), None);
    assert_eq!(banners.config, Some(banner));
    assert_eq!(
        banners.press(first(&banners), BannerHit::Action(0)),
        Some(PressEffect::OpenSettings)
    );
    assert_eq!(banners.config, None);
}

#[test]
fn a_click_anywhere_closes_the_configuration_error_banner() {
    let mut banners = Banners {
        config: Some(config_banner(ConfigErrorKind::InvalidValue)),
        ..Banners::default()
    };

    assert_eq!(banners.press(first(&banners), BannerHit::Body), None);
    assert_eq!(banners.config, None);
}

#[test]
fn only_the_close_action_dismisses_a_notice() {
    let mut banners = Banners {
        refused_text: Some("text".to_owned()),
        ssh_unsupported: Some(SshUnsupported {
            host: "user@host".to_owned(),
            reason: "base64".to_owned(),
        }),
        tmux_too_old: Some(None),
        local: true,
        ..Banners::default()
    };

    for remaining in (1..=4).rev() {
        let shown = |banners: &Banners| {
            usize::from(banners.refused_text.is_some())
                + usize::from(banners.ssh_unsupported.is_some())
                + usize::from(banners.tmux_too_old.is_some())
                + usize::from(banners.local)
        };
        banners.press(first(&banners), BannerHit::Body);
        assert_eq!(shown(&banners), remaining);
        banners.press(first(&banners), CLOSE);
        assert_eq!(shown(&banners), remaining - 1);
    }
}

#[test]
fn restart_asks_the_session_to_restart() {
    let mut banners = Banners::default();
    banners.restart.set(Some(Version::new(999, 0, 0)));
    let action = |wanted| {
        let index = RestartAction::ALL
            .iter()
            .position(|&action| action == wanted);
        BannerHit::Action(index.unwrap())
    };

    assert_eq!(
        banners.press(first(&banners), action(RestartAction::Restart)),
        Some(PressEffect::Restart)
    );
    assert_eq!(
        banners.press(first(&banners), action(RestartAction::Close)),
        None
    );
    assert_eq!(banners.restart.visible(), None);
}

#[test]
fn the_update_banner_opens_its_release_or_ignores_it() {
    let release = Release {
        tag: "v999.0.0".to_owned(),
        url: "https://example.com/release".to_owned(),
    };
    let mut banners = Banners::default();
    banners.update.set(Some(release.clone()));
    let action = |wanted| {
        let index = UpdateAction::ALL
            .iter()
            .position(|&action| action == wanted);
        BannerHit::Action(index.unwrap())
    };

    assert_eq!(
        banners.press(first(&banners), action(UpdateAction::Open)),
        Some(PressEffect::Open(release.url))
    );
    assert_eq!(
        banners.press(first(&banners), action(UpdateAction::Ignore)),
        None
    );
    assert_eq!(banners.ignored_tag, Some(release.tag));
    assert_eq!(banners.update.visible(), None);
}
