use super::*;

fn level(host: &str, cwd: &str) -> Level {
    Level {
        kind: Default::default(),
        id: 1,
        host: host.into(),
        alias: None,
        home: "/home/deploy".into(),
        cwd: cwd.into(),
    }
}

#[test]
fn a_remote_context_comes_from_the_ssh_level_and_the_command_line() {
    let context = RuleContext::remote(
        &level("root@prod", "/srv/app"),
        Some("LANG=C /usr/bin/vim x"),
    );
    assert_eq!(context.user.as_deref(), Some("root"));
    assert_eq!(context.host.as_deref(), Some("prod"));
    assert_eq!(context.dir.as_deref(), Some("/srv/app"));
    assert_eq!(context.home.as_deref(), Some("/home/deploy"));
    assert_eq!(context.command.as_deref(), Some("vim"));

    // At a prompt, without a user nor a known directory.
    let context = RuleContext::remote(&level("prod", ""), None);
    assert_eq!(context.user, None);
    assert_eq!(context.host.as_deref(), Some("prod"));
    assert_eq!(context.dir, None);
    assert_eq!(context.command, None);
}

#[test]
fn a_command_line_of_assignments_runs_no_program() {
    assert_eq!(program_of("A=1 B=2"), None);
    assert_eq!(program_of("./build.sh --x=1").as_deref(), Some("build.sh"));
}

#[test]
fn a_remote_context_keeps_the_alias_beside_the_host_name() {
    let mut level = level("root@10.0.0.1", "");
    level.alias = Some("prod".into());
    let context = RuleContext::remote(&level, None);
    assert_eq!(context.host.as_deref(), Some("10.0.0.1"));
    assert_eq!(context.host_alias.as_deref(), Some("prod"));
}
