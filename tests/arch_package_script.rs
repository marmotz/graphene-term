//! Runs `scripts/build-arch-package.sh` against a local fake release (file:// URLs)
//! with a stubbed `makepkg`, and checks the resolved tag, the rendered PKGBUILD and the
//! files written for the AUR.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

const ARCHIVE_SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-arch-package-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("releases")).unwrap();
        Self { dir }
    }

    /// Publishes a fake release `tag` whose SHA256SUMS lists its tarball.
    fn release(&self, tag: &str) {
        self.release_with_sums(
            tag,
            &format!("{ARCHIVE_SHA}  dist/graphene-{tag}-x86_64-linux-gnu.tar.gz\n"),
        );
    }

    /// Publishes a fake release `tag` whose SHA256SUMS lists an AppImage and `lines`.
    fn release_with_sums(&self, tag: &str, lines: &str) {
        let dir = self.dir.join("releases").join(tag);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SHA256SUMS"),
            format!("ffff  dist/graphene-{tag}-x86_64.AppImage\n{lines}"),
        )
        .unwrap();
    }

    /// Writes the releases API response listing `tags`, newest first.
    fn api(&self, tags: &[&str]) {
        let entries: Vec<String> = tags
            .iter()
            .map(|t| format!("{{\"tag_name\":\"{t}\"}}"))
            .collect();
        fs::write(
            self.dir.join("api.json"),
            format!("[{}]", entries.join(",")),
        )
        .unwrap();
    }

    /// Runs the script; the `makepkg` stub logs its arguments, copies the PKGBUILD it
    /// was given next to the sandbox, prints a package path for `--packagelist` and the
    /// version for `--printsrcinfo`.
    fn run(&self, args: &[&str]) -> Output {
        let makepkg = self.dir.join("makepkg");
        fs::write(
            &makepkg,
            format!(
                "#!/usr/bin/env bash\n\
                 echo \"$*\" >> '{log}'\n\
                 if [[ $1 == --packagelist ]]; then echo \"$PKGDEST/pkg.tar.zst\"; exit; fi\n\
                 if [[ $1 == --printsrcinfo ]]; then\n\
                   source ./PKGBUILD\n\
                   printf 'pkgbase = %s\\n\\tpkgver = %s\\n\\tpkgrel = %s\\n' \"$pkgname\" \"$pkgver\" \"$pkgrel\"\n\
                   exit\n\
                 fi\n\
                 cp PKGBUILD '{pkgbuild}'\n",
                log = self.dir.join("makepkg.log").display(),
                pkgbuild = self.dir.join("PKGBUILD").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&makepkg, fs::Permissions::from_mode(0o755)).unwrap();

        Command::new("bash")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/build-arch-package.sh"))
            .args(args)
            .env(
                "GRAPHENE_RELEASES_API",
                format!("file://{}", self.dir.join("api.json").display()),
            )
            .env(
                "GRAPHENE_DOWNLOAD_URL",
                format!("file://{}", self.dir.join("releases").display()),
            )
            .env("MAKEPKG", makepkg)
            .env("DIST_DIR", self.dir.join("dist"))
            .output()
            .expect("run build-arch-package.sh")
    }

    fn pkgbuild(&self) -> String {
        fs::read_to_string(self.dir.join("PKGBUILD")).unwrap()
    }

    fn makepkg_log(&self) -> String {
        fs::read_to_string(self.dir.join("makepkg.log")).unwrap_or_default()
    }

    fn aur_file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join("dist/aur").join(name)).unwrap()
    }

    /// The names of the files in `dist/aur/`, sorted.
    fn aur_files(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.dir.join("dist/aur"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "build-arch-package.sh failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn builds_the_most_recent_release_by_default() {
    let sandbox = Sandbox::new();
    sandbox.api(&["v0.1.0-dev.20261113205256", "v0.1.0-dev.20261112211438"]);
    sandbox.release("v0.1.0-dev.20261113205256");

    let output = sandbox.run(&[]);
    assert_success(&output);

    let stderr = stderr(&output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let package = stdout.trim_end();
    assert!(package.ends_with("/dist/pkg.tar.zst"), "{stdout}");
    assert!(
        stderr.ends_with(&format!("install it with:\n  sudo pacman -U {package}\n")),
        "{stderr}"
    );
    let pkgbuild = sandbox.pkgbuild();
    assert!(
        pkgbuild.contains("pkgver=0.1.0.r20261113205256\n"),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains(
            "releases/download/v0.1.0-dev.20261113205256/\
             graphene-v0.1.0-dev.20261113205256-x86_64-linux-gnu.tar.gz"
        ),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains(&format!("sha256sums=('{ARCHIVE_SHA}')")),
        "{pkgbuild}"
    );
    assert!(!sandbox.dir.join("dist/build").exists());
}

#[test]
fn builds_the_requested_version_with_or_without_the_v_prefix() {
    for arg in ["v0.2.0", "0.2.0"] {
        let sandbox = Sandbox::new();
        sandbox.api(&["v0.3.0"]);
        sandbox.release("v0.2.0");

        let output = sandbox.run(&[arg]);
        assert_success(&output);

        let pkgbuild = sandbox.pkgbuild();
        assert!(pkgbuild.contains("pkgver=0.2.0\n"), "{arg}: {pkgbuild}");
        assert!(
            pkgbuild.contains("cd \"graphene-v0.2.0-x86_64-linux-gnu\""),
            "{arg}: {pkgbuild}"
        );
    }
}

#[test]
fn packages_a_release_whose_tarball_has_the_former_name() {
    let sandbox = Sandbox::new();
    sandbox.release_with_sums(
        "v0.5.1",
        &format!("{ARCHIVE_SHA}  dist/graphene-v0.5.1-x86_64-unknown-linux-gnu.tar.gz\n"),
    );

    let output = sandbox.run(&["v0.5.1", "2"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    assert!(
        pkgbuild
            .contains("releases/download/v0.5.1/graphene-v0.5.1-x86_64-unknown-linux-gnu.tar.gz"),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains("cd \"graphene-v0.5.1-x86_64-unknown-linux-gnu\""),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains(&format!("sha256sums=('{ARCHIVE_SHA}')")),
        "{pkgbuild}"
    );
}

#[test]
fn fails_when_the_release_has_no_linux_tarball() {
    let sandbox = Sandbox::new();
    sandbox.release_with_sums("v0.6.0", "");

    let output = sandbox.run(&["v0.6.0"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains(
            "graphene-v0.6.0-x86_64-linux-gnu.tar.gz is not listed in the SHA256SUMS of release v0.6.0"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn rejects_an_unexpected_version() {
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["0.2"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("unexpected version"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn fails_when_the_release_does_not_exist() {
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["v9.9.9"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("cannot download SHA256SUMS"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn fails_when_there_is_no_release() {
    let sandbox = Sandbox::new();
    sandbox.api(&[]);
    let output = sandbox.run(&[]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("no release found"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn uses_revision_1_by_default() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");

    let output = sandbox.run(&["v0.2.0"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    assert!(pkgbuild.contains("pkgrel=1\n"), "{pkgbuild}");
    assert!(
        !pkgbuild.contains("@PKG"),
        "unrendered placeholder: {pkgbuild}"
    );
}

#[test]
fn uses_the_requested_revision() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");

    let output = sandbox.run(&["v0.2.0", "3"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    assert!(pkgbuild.contains("pkgrel=3\n"), "{pkgbuild}");
    assert!(
        sandbox.aur_file(".SRCINFO").contains("\tpkgrel = 3\n"),
        "{}",
        sandbox.aur_file(".SRCINFO")
    );
    assert!(
        stderr(&output).contains("building graphene-term-bin 0.2.0-3 from release v0.2.0"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn rejects_an_invalid_revision() {
    for revision in ["0", "-1", "1.5", "abc", "01", ""] {
        let sandbox = Sandbox::new();
        sandbox.release("v0.2.0");

        let output = sandbox.run(&["v0.2.0", revision]);
        assert!(!output.status.success(), "{revision:?} was accepted");
        assert!(
            stderr(&output).contains("invalid revision"),
            "{revision:?}: {}",
            stderr(&output)
        );
        assert!(sandbox.makepkg_log().is_empty(), "{revision:?}");
    }
}

#[test]
fn rejects_extra_arguments() {
    let sandbox = Sandbox::new();
    let output = sandbox.run(&["v0.2.0", "1", "extra"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("usage:"), "{}", stderr(&output));
}

#[test]
fn builds_without_checking_the_dependencies() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");

    let output = sandbox.run(&["v0.2.0"]);
    assert_success(&output);

    let log = sandbox.makepkg_log();
    let build = log
        .lines()
        .find(|line| line.contains("--cleanbuild"))
        .unwrap_or_else(|| panic!("no build in {log}"));
    assert!(build.split(' ').any(|arg| arg == "--nodeps"), "{log}");
}

#[test]
fn writes_the_files_to_publish_on_the_aur() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");

    let output = sandbox.run(&["v0.2.0", "2"]);
    assert_success(&output);

    assert_eq!(sandbox.aur_files(), [".SRCINFO", "LICENSE", "PKGBUILD"]);
    assert_eq!(sandbox.aur_file("PKGBUILD"), sandbox.pkgbuild());
    assert_eq!(
        sandbox.aur_file(".SRCINFO"),
        "pkgbase = graphene-term-bin\n\tpkgver = 0.2.0\n\tpkgrel = 2\n"
    );
    let license = sandbox.aur_file("LICENSE");
    assert_eq!(
        license,
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/aur/LICENSE"))
            .unwrap()
    );
    assert!(
        license.contains("Permission to use, copy, modify, and/or distribute"),
        "{license}"
    );
}

#[test]
fn replaces_the_aur_files_of_a_previous_run() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");
    let stale = sandbox.dir.join("dist/aur/stale");
    fs::create_dir_all(stale.parent().unwrap()).unwrap();
    fs::write(&stale, "").unwrap();

    let output = sandbox.run(&["v0.2.0"]);
    assert_success(&output);

    assert_eq!(sandbox.aur_files(), [".SRCINFO", "LICENSE", "PKGBUILD"]);
}

#[test]
fn declares_the_libraries_loaded_at_run_time() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.2.0");

    let output = sandbox.run(&["v0.2.0"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    assert!(
        pkgbuild.contains(
            "depends=('glibc' 'libgcc' 'libglvnd' 'libx11' 'libxcursor' 'libxi' 'libxkbcommon'\n         'libxkbcommon-x11' 'wayland')\n"
        ),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains("optdepends=('vulkan-icd-loader: Vulkan rendering backend')\n"),
        "{pkgbuild}"
    );
}
