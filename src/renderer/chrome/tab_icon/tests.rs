use std::collections::BTreeSet;

use super::*;

fn context(command: Option<&str>, host: Option<&str>) -> RuleContext {
    RuleContext {
        command: command.map(str::to_owned),
        host: host.map(str::to_owned),
        ..RuleContext::default()
    }
}

#[test]
fn programs_have_their_icon() {
    for (program, icon) in [
        ("zsh", TabIcon::Shell),
        ("pwsh.exe", TabIcon::Shell),
        ("nvim", TabIcon::Editor),
        ("ssh", TabIcon::Ssh),
        ("podman", TabIcon::Docker),
        ("lazygit", TabIcon::Git),
        ("python3.12", TabIcon::Python),
        ("sqlite3", TabIcon::Database),
        ("cargo", TabIcon::Rust),
        ("k9s", TabIcon::Kubernetes),
        ("7z", TabIcon::Program),
        ("sleep", TabIcon::Program),
    ] {
        assert_eq!(TabIcon::of_program(program), icon, "{program}");
    }
}

#[test]
fn a_program_is_listed_once() {
    let mut seen = BTreeSet::new();
    for (_, names) in PROGRAMS {
        for name in *names {
            assert!(seen.insert(*name), "{name}");
        }
    }
}

#[test]
fn the_context_gives_the_icon() {
    let of = |context: &RuleContext| TabIcon::of_context(Some(context));
    assert_eq!(TabIcon::of_context(None), TabIcon::Shell);
    assert_eq!(of(&context(Some("vim"), None)), TabIcon::Editor);
    assert_eq!(of(&context(None, Some("server"))), TabIcon::Ssh);
    assert_eq!(of(&context(Some("git"), Some("server"))), TabIcon::Git);
}

#[test]
fn a_manual_icon_wins_and_the_automatic_one_can_be_turned_off() {
    let vim = context(Some("vim"), None);
    let shown = |manual, automatic, tmux| TabIcon::shown(manual, automatic, tmux, Some(&vim));
    assert_eq!(shown(None, true, false), Some(TabIcon::Editor));
    assert_eq!(shown(None, false, false), None);
    assert_eq!(shown(None, true, true), None);
    for (automatic, tmux) in [(false, false), (true, true)] {
        assert_eq!(
            shown(Some(TabIcon::Git), automatic, tmux),
            Some(TabIcon::Git)
        );
    }
}

#[test]
fn names_are_unique_and_match_their_serialized_form() {
    let names: BTreeSet<_> = TabIcon::ALL.iter().map(|icon| icon.name()).collect();
    assert_eq!(names.len(), TabIcon::ALL.len());
    for icon in TabIcon::ALL {
        let text = toml::Value::try_from(icon).unwrap();
        assert_eq!(text.as_str(), Some(icon.name()));
        assert_eq!(text.try_into::<TabIcon>().unwrap(), icon);
    }
}
