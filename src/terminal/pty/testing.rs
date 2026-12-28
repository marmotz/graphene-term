use std::sync::mpsc::{self, Receiver};

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;

use super::super::tmux::{GatewayHandle, TmuxEvent};
use super::*;

/// Whether there is a tmux to test with; says so when there is none.
pub fn tmux_installed() -> bool {
    let found = std::process::Command::new("tmux").arg("-V").output();
    if found.is_err() {
        eprintln!("skipped: tmux is not installed");
    }
    found.is_ok()
}

/// A client in control mode, stopped at the end of the test.
pub struct TmuxClient {
    pub handle: GatewayHandle,
    pub events: Receiver<TmuxEvent>,
    stop: Box<dyn Fn()>,
}

impl Drop for TmuxClient {
    fn drop(&mut self) {
        (self.stop)();
    }
}

/// A tmux server of its own, stopped at the end of the test.
pub struct TmuxServer(String);

impl TmuxServer {
    /// Starts the session `work`, of one pane running `program`, on a server named after
    /// the test `name`.
    pub fn start(name: &str, program: &str) -> Self {
        let server = Self(format!("graphene-test-{}-{name}", std::process::id()));
        server.run(&[
            "new-session",
            "-d",
            "-s",
            "work",
            "-x",
            "60",
            "-y",
            "12",
            program,
        ]);
        server
    }

    /// Attaches a client in control mode to the session.
    pub fn attach(&self) -> TmuxClient {
        let script = format!(
            "unset TMUX; exec tmux -L {} -f /dev/null -CC attach-session -t work",
            self.0
        );
        let options = tty::Options {
            shell: Some(tty::Shell::new("/bin/sh".into(), vec!["-c".into(), script])),
            env: [("TERM".to_owned(), "xterm-256color".to_owned())].into(),
            ..Default::default()
        };
        let size = WindowSize {
            num_lines: 5,
            num_cols: 20,
            cell_width: 8,
            cell_height: 16,
        };
        let handle = GatewayHandle::default();
        let (sender, events) = mpsc::channel();
        let term = Term::new(Config::default(), &TermSize::new(20, 5), VoidListener);
        let pty_loop = PtyLoop::new(
            Arc::new(FairMutex::new(term)),
            Arc::new(Mutex::new(Timeline::new(100))),
            "token".to_owned(),
            Arc::new(Mutex::new(ImageStore::new())),
            size,
            VoidListener,
            tty::new(&options, size, 0).unwrap(),
        )
        .unwrap()
        .with_tmux(Gateway::new(handle.clone(), move |event| {
            // The test may be over.
            if sender.send(event).is_err() {
                eprintln!("event after the end of the test");
            }
        }));
        let input = pty_loop.sender();
        handle.connect({
            let input = input.clone();
            move |bytes| input.send(Msg::Input(bytes.into()))
        });
        pty_loop.spawn();
        TmuxClient {
            handle,
            events,
            stop: Box::new(move || input.send(Msg::Shutdown)),
        }
    }

    /// The command `tmux` on this server, without the configuration of the user.
    pub fn command(&self) -> std::process::Command {
        let mut command = std::process::Command::new("tmux");
        command.args(["-L", &self.0, "-f", "/dev/null"]);
        command.env_remove("TMUX");
        command
    }

    pub fn run(&self, args: &[&str]) -> String {
        let output = self.command().args(args).output().unwrap();
        assert!(output.status.success(), "tmux {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }
}

impl Drop for TmuxServer {
    fn drop(&mut self) {
        if let Err(error) = self.command().arg("kill-server").output() {
            eprintln!("the tmux server {} is not stopped: {error}", self.0);
        }
    }
}
