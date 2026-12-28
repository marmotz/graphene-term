//! Runs `scripts/build-arch-package.sh` against a local fake release (file:// URLs)
//! with a stubbed `makepkg`, and checks the resolved tag, the rendered PKGBUILD and the
//! files written for the AUR, for each architecture. The `--source` mode runs with a
//! stubbed `cargo`.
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
const ARM_SHA: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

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

    /// Publishes a fake release `tag` whose SHA256SUMS lists its x86_64 and aarch64
    /// tarballs.
    fn release_with_arm(&self, tag: &str) {
        self.release_with_sums(
            tag,
            &format!(
                "{ARM_SHA}  dist/graphene-{tag}-aarch64-linux-gnu.tar.gz\n\
                 {ARCHIVE_SHA}  dist/graphene-{tag}-x86_64-linux-gnu.tar.gz\n"
            ),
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

    /// Writes a `cargo` stub that logs its arguments and "builds" a `graphene` binary
    /// printing `version_output`.
    fn cargo_stub(&self, version_output: &str) {
        let release = self.dir.join("target/release");
        write_executable(
            &self.dir.join("cargo"),
            &format!(
                "#!/usr/bin/env bash\n\
                 echo \"$*\" >> '{log}'\n\
                 echo compiling\n\
                 mkdir -p '{release}'\n\
                 printf '#!/usr/bin/env bash\\necho \"{version_output}\"\\n' > '{release}/graphene'\n\
                 chmod +x '{release}/graphene'\n",
                log = self.dir.join("cargo.log").display(),
                release = release.display(),
            ),
        );
    }

    /// Runs the script; the `makepkg` stub logs its arguments, copies the PKGBUILD it
    /// was given next to the sandbox, prints a package path for `--packagelist` and the
    /// version for `--printsrcinfo`.
    fn run(&self, args: &[&str]) -> Output {
        self.run_on("x86_64", args)
    }

    /// Like `run`, on a machine of architecture `arch`.
    fn run_on(&self, arch: &str, args: &[&str]) -> Output {
        let makepkg = self.dir.join("makepkg");
        write_executable(
            &makepkg,
            &format!(
                "#!/usr/bin/env bash\n\
                 echo \"$*\" >> '{log}'\n\
                 if [[ $1 == --packagelist ]]; then echo \"$PKGDEST/pkg.tar.zst\"; exit; fi\n\
                 if [[ $1 == --printsrcinfo ]]; then\n\
                   source ./PKGBUILD\n\
                   printf 'pkgbase = %s\\n\\tpkgver = %s\\n\\tpkgrel = %s\\n' \"$pkgname\" \"$pkgver\" \"$pkgrel\"\n\
                   exit\n\
                 fi\n\
                 cp PKGBUILD '{pkgbuild}'\n\
                 for f in *.tar.gz; do [[ -f $f ]] && cp \"$f\" '{sandbox}'; done\n\
                 true\n",
                sandbox = self.dir.display(),
                log = self.dir.join("makepkg.log").display(),
                pkgbuild = self.dir.join("PKGBUILD").display()
            ),
        );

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
            .env("GRAPHENE_ARCH", arch)
            .env("MAKEPKG", makepkg)
            .env("CARGO", self.dir.join("cargo"))
            .env("CARGO_TARGET_DIR", self.dir.join("target"))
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

fn write_executable(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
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
        pkgbuild.contains(&format!("sha256sums_x86_64=('{ARCHIVE_SHA}')")),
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
            pkgbuild.contains("cd \"graphene-v0.2.0-${CARCH}-linux-gnu\""),
            "{arg}: {pkgbuild}"
        );
    }
}

#[test]
fn packages_both_architectures_of_a_release() {
    let sandbox = Sandbox::new();
    sandbox.release_with_arm("v0.10.0");

    let output = sandbox.run(&["v0.10.0"]);
    assert_success(&output);

    let pkgbuild = sandbox.aur_file("PKGBUILD");
    assert!(
        pkgbuild.contains("arch=('x86_64' 'aarch64')\n"),
        "{pkgbuild}"
    );
    for (arch, sha) in [("x86_64", ARCHIVE_SHA), ("aarch64", ARM_SHA)] {
        let archive = format!("graphene-v0.10.0-{arch}-linux-gnu.tar.gz");
        assert!(
            pkgbuild.contains(&format!(
                "source_{arch}=(\"{archive}::https://github.com/marmotz/graphene-term/\
                 releases/download/v0.10.0/{archive}\")\n"
            )),
            "{pkgbuild}"
        );
        assert!(
            pkgbuild.contains(&format!("sha256sums_{arch}=('{sha}')\n")),
            "{pkgbuild}"
        );
    }
    assert!(
        pkgbuild.contains("cd \"graphene-v0.10.0-${CARCH}-linux-gnu\""),
        "{pkgbuild}"
    );
}

#[test]
fn packages_only_x86_64_when_the_release_has_no_aarch64_tarball() {
    let sandbox = Sandbox::new();
    sandbox.release("v0.9.0");

    let output = sandbox.run(&["v0.9.0"]);
    assert_success(&output);

    let pkgbuild = sandbox.aur_file("PKGBUILD");
    assert!(pkgbuild.contains("arch=('x86_64')\n"), "{pkgbuild}");
    assert!(!pkgbuild.contains("aarch64"), "{pkgbuild}");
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
        pkgbuild.contains("cd \"graphene-v0.5.1-${CARCH}-unknown-linux-gnu\""),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains(&format!("sha256sums_x86_64=('{ARCHIVE_SHA}')")),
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

#[test]
fn builds_the_source_code() {
    let sandbox = Sandbox::new();
    sandbox.cargo_stub("graphene 0.2.0-dev.20261113205256");

    let output = sandbox.run(&["--source"]);
    assert_success(&output);

    assert_eq!(
        fs::read_to_string(sandbox.dir.join("cargo.log")).unwrap(),
        "build --release --locked\n"
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(stdout.ends_with("/dist/pkg.tar.zst\n"), "{stdout}");
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(
        stderr(&output)
            .contains("building graphene-term-bin 0.2.0.r20261113205256-1 from the source code"),
        "{}",
        stderr(&output)
    );

    let archive = "graphene-v0.2.0-dev.20261113205256-x86_64-linux-gnu.tar.gz";
    let sha = Command::new("sha256sum")
        .arg(sandbox.dir.join(archive))
        .output()
        .unwrap();
    let sha = String::from_utf8(sha.stdout).unwrap();
    let sha = sha.split(' ').next().unwrap();
    let pkgbuild = sandbox.pkgbuild();
    assert!(
        pkgbuild.contains(&format!("source_x86_64=(\"{archive}\")\n")),
        "{pkgbuild}"
    );
    assert!(
        pkgbuild.contains(&format!("sha256sums_x86_64=('{sha}')")),
        "{pkgbuild}"
    );

    // Every file installed by the PKGBUILD is in the archive.
    let listing = Command::new("tar")
        .arg("-tzf")
        .arg(sandbox.dir.join(archive))
        .output()
        .unwrap();
    let listing = String::from_utf8(listing.stdout).unwrap();
    for line in pkgbuild.lines() {
        if let Some(install) = line.trim().strip_prefix("install -Dm") {
            let file = install.split(' ').nth(1).unwrap();
            let entry = format!("graphene-v0.2.0-dev.20261113205256-x86_64-linux-gnu/{file}");
            assert!(listing.lines().any(|l| l == entry), "{entry}: {listing}");
        }
    }

    assert!(!sandbox.dir.join("dist/aur").exists());
    assert!(!sandbox.dir.join("dist/build").exists());
}

#[test]
fn builds_the_source_code_with_the_requested_revision() {
    let sandbox = Sandbox::new();
    sandbox.cargo_stub("graphene 0.2.0");

    let output = sandbox.run(&["--source", "3"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    assert!(pkgbuild.contains("pkgver=0.2.0\n"), "{pkgbuild}");
    assert!(pkgbuild.contains("pkgrel=3\n"), "{pkgbuild}");
}

#[test]
fn builds_the_source_code_for_the_architecture_of_the_machine() {
    let sandbox = Sandbox::new();
    sandbox.cargo_stub("graphene 0.2.0");

    let output = sandbox.run_on("aarch64", &["--source"]);
    assert_success(&output);

    let pkgbuild = sandbox.pkgbuild();
    let archive = "graphene-v0.2.0-aarch64-linux-gnu.tar.gz";
    assert!(sandbox.dir.join(archive).exists());
    assert!(pkgbuild.contains("arch=('aarch64')\n"), "{pkgbuild}");
    assert!(
        pkgbuild.contains(&format!("source_aarch64=(\"{archive}\")\n")),
        "{pkgbuild}"
    );
    assert!(pkgbuild.contains("sha256sums_aarch64=('"), "{pkgbuild}");
    assert!(!pkgbuild.contains("x86_64"), "{pkgbuild}");
}

#[test]
fn rejects_an_unsupported_architecture_of_the_source_mode() {
    let sandbox = Sandbox::new();
    sandbox.cargo_stub("graphene 0.2.0");

    let output = sandbox.run_on("riscv64", &["--source"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("unsupported architecture: riscv64"),
        "{}",
        stderr(&output)
    );
    assert!(sandbox.makepkg_log().is_empty());
}

#[test]
fn rejects_invalid_arguments_of_the_source_mode_before_building() {
    for (args, message) in [
        (&["--source", "0"][..], "invalid revision"),
        (&["--source", ""], "invalid revision"),
        (&["--source", "1", "2"], "usage:"),
    ] {
        let sandbox = Sandbox::new();
        sandbox.cargo_stub("graphene 0.2.0");

        let output = sandbox.run(args);
        assert!(!output.status.success(), "{args:?} was accepted");
        assert!(
            stderr(&output).contains(message),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(!sandbox.dir.join("cargo.log").exists(), "{args:?}");
    }
}

#[test]
fn fails_on_an_unexpected_version_of_the_built_binary() {
    let sandbox = Sandbox::new();
    sandbox.cargo_stub("something else");

    let output = sandbox.run(&["--source"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("--version' output: something else"),
        "{}",
        stderr(&output)
    );
    assert!(sandbox.makepkg_log().is_empty());
}
