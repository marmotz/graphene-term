//! Checks invariants of `.github/workflows/release.yml`, `aur.yml` and `pages.yml` that
//! are easy to regress.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::fs;

fn workflow() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/release.yml"
    ))
    .unwrap()
}

fn aur_workflow() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/aur.yml"
    ))
    .unwrap()
}

fn pages_workflow() -> String {
    fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/pages.yml"
    ))
    .unwrap()
}

/// Returns the lines of the given top-level job, trimmed, header excluded.
fn job_lines<'a>(workflow: &'a str, job: &str) -> Vec<&'a str> {
    let header = format!("  {job}:");
    workflow
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        // A new top-level job starts with exactly two spaces of indentation.
        .take_while(|line| {
            !(line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':'))
        })
        .map(str::trim)
        .collect()
}

/// Returns the `runs-on` value of the given top-level job.
fn job_runner(workflow: &str, job: &str) -> Option<String> {
    let header = format!("  {job}:");
    let mut in_job = false;
    for line in workflow.lines() {
        if line == header {
            in_job = true;
            continue;
        }
        if in_job {
            // A new top-level job starts with exactly two spaces of indentation.
            if line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':')
            {
                return None;
            }
            if let Some(value) = line.trim().strip_prefix("runs-on:") {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

#[test]
fn linux_release_is_built_on_a_pinned_ubuntu_with_an_old_enough_glibc() {
    let workflow = workflow();

    let runner = job_runner(&workflow, "linux").expect("linux job must declare runs-on");
    assert_eq!(runner, "${{ matrix.runner }}");
    let runners: Vec<&str> = job_lines(&workflow, "linux")
        .iter()
        .filter_map(|line| line.strip_prefix("- runner: "))
        .collect();
    assert_eq!(
        runners,
        ["ubuntu-24.04", "ubuntu-24.04-arm"],
        "Linux release binaries must be built on ubuntu-24.04 (glibc 2.39) so they run on \
         Debian 13 and similar distributions; ubuntu-latest moved to glibc 2.43"
    );
}

#[test]
fn each_linux_architecture_has_its_own_tools_caches_and_artifact() {
    let workflow = workflow();
    let linux = job_lines(&workflow, "linux");
    for expected in [
        "arch: x86_64",
        "arch: aarch64",
        "APPIMAGETOOL_ARCH: ${{ matrix.arch }}",
        "APPIMAGETOOL_SHA256: ${{ matrix.appimagetool_sha256 }}",
        "name: release-linux-${{ matrix.arch }}",
    ] {
        assert!(linux.contains(&expected), "linux needs `{expected}`");
    }
    let shas = linux
        .iter()
        .filter(|line| line.starts_with("appimagetool_sha256: "))
        .count();
    assert_eq!(shas, 2);
    assert!(
        linux
            .iter()
            .any(|line| line.contains("appimagetool-${APPIMAGETOOL_ARCH}.AppImage"))
    );
    let keys: Vec<&&str> = linux
        .iter()
        .filter(|line| line.starts_with("key: "))
        .collect();
    assert_eq!(keys.len(), 2);
    for key in keys {
        assert!(key.contains("${{ runner.arch }}"), "{key}");
    }
}

#[test]
fn a_version_without_changelog_is_rejected_before_the_builds() {
    let workflow = workflow();
    let guard = job_lines(&workflow, "guard");
    let position = |expected: &str| guard.iter().position(|line| *line == expected);
    let notes = position("node scripts/changeset.mjs notes \"$version\" > /dev/null")
        .expect("guard must check that the changelog has the version");
    let output = position("echo \"tag=$GITHUB_REF_NAME\" >> \"$GITHUB_OUTPUT\"").unwrap();
    assert!(notes < output);
    for job in ["linux", "macos"] {
        assert!(job_lines(&workflow, job).contains(&"needs: guard"), "{job}");
    }
}

#[test]
fn release_notes_come_from_the_changelog() {
    let workflow = workflow();
    let publish = job_lines(&workflow, "publish");
    let position = |expected: &str| publish.iter().position(|line| *line == expected);
    let notes = position(
        "run: node scripts/changeset.mjs notes \"${TAG#v}\" > \"$RUNNER_TEMP/release-notes.md\"",
    )
    .expect("publish must extract the notes of the tag from the changelog");
    let create = position("--notes-file \"$RUNNER_TEMP/release-notes.md\"")
        .expect("publish must create the release with these notes");
    assert!(notes < create);
}

#[test]
fn the_aur_package_is_published_after_the_release() {
    let workflow = workflow();
    let aur = job_lines(&workflow, "aur");
    assert!(
        aur.contains(&"needs: [guard, publish]"),
        "the AUR package downloads the published release: {aur:?}"
    );
    assert!(aur.contains(&"uses: ./.github/workflows/aur.yml"));
    assert!(aur.contains(&"tag: ${{ needs.guard.outputs.release_tag }}"));
    assert!(aur.contains(&"AUR_SSH_PRIVATE_KEY: ${{ secrets.AUR_SSH_PRIVATE_KEY }}"));
}

#[test]
fn the_aur_ssh_key_stays_out_of_the_job_that_builds_and_runs_the_package() {
    let workflow = aur_workflow();
    let package = job_lines(&workflow, "package");
    assert!(!package.is_empty(), "aur.yml must have a package job");
    assert!(
        package
            .iter()
            .all(|line| !line.contains("AUR_SSH_PRIVATE_KEY")),
        "the package job runs the downloaded binary: it must not see the key"
    );
    let push = job_lines(&workflow, "push");
    assert!(push.contains(&"needs: package"));
    assert!(
        push.iter()
            .any(|line| line.contains("secrets.AUR_SSH_PRIVATE_KEY"))
    );
}

#[test]
fn the_aur_artifact_keeps_the_srcinfo() {
    let workflow = aur_workflow();
    let package = job_lines(&workflow, "package");
    let position = |expected: &str| package.iter().position(|line| *line == expected);
    let name = position("name: aur-files").expect("package must upload the aur-files artifact");
    let hidden = position("include-hidden-files: true")
        .expect("upload-artifact leaves out hidden files such as .SRCINFO by default");
    assert!(name < hidden);
}

#[test]
fn the_aur_is_published_with_strict_host_key_checking() {
    let workflow = aur_workflow();
    let push = job_lines(&workflow, "push");
    let ssh = push
        .iter()
        .find(|line| line.starts_with("export GIT_SSH_COMMAND="))
        .expect("push must give publish-aur.sh its SSH command");
    assert!(ssh.contains("-o StrictHostKeyChecking=yes"), "{ssh}");
    assert!(ssh.contains("packaging/aur/known_hosts"), "{ssh}");
    assert!(push.contains(&"group: aur"));
    assert!(push.contains(&"cancel-in-progress: false"));
}

#[test]
fn the_homebrew_cask_is_published_after_the_release() {
    let workflow = workflow();
    let cask = job_lines(&workflow, "cask");
    assert!(
        cask.contains(&"needs: [guard, publish]"),
        "the cask reads the sums of the published release: {cask:?}"
    );
    let check = line_of(&cask, "- name: Check the Homebrew tap SSH key");
    let publish = line_of(&cask, "scripts/publish-cask.sh \"$TAG\"");
    assert!(check < publish);
    line_of(&cask, "TAG: ${{ needs.guard.outputs.release_tag }}");
}

#[test]
fn the_tap_is_published_with_strict_host_key_checking() {
    let workflow = workflow();
    let cask = job_lines(&workflow, "cask");
    let ssh = cask
        .iter()
        .find(|line| line.starts_with("export GIT_SSH_COMMAND="))
        .expect("cask must give publish-cask.sh its SSH command");
    assert!(ssh.contains("-o StrictHostKeyChecking=yes"), "{ssh}");
    assert!(ssh.contains("packaging/homebrew/known_hosts"), "{ssh}");
    // Only the steps of this job see the deploy key of the tap.
    let secret = "secrets.HOMEBREW_TAP_SSH_KEY";
    let in_job = cask.iter().filter(|line| line.contains(secret)).count();
    assert_eq!(in_job, 2);
    assert_eq!(workflow.matches(secret).count(), in_job);
}

#[test]
fn every_release_file_is_attested_before_the_release_is_published() {
    let workflow = workflow();
    let publish = job_lines(&workflow, "publish");
    let position = |expected: &str| publish.iter().position(|line| *line == expected);
    for permission in ["id-token: write", "attestations: write"] {
        assert!(position(permission).is_some(), "publish needs {permission}");
    }

    let checksums = position("- name: Create checksums").unwrap();
    let attest = publish
        .iter()
        .position(|line| line.starts_with("uses: actions/attest@"))
        .expect("publish must attest the release files");
    let release = position("- name: Publish release").unwrap();
    // After the checksums, so that SHA256SUMS is attested with the packages, and before
    // the publication, so that a failed attestation publishes nothing.
    assert!(checksums < attest && attest < release);
    assert_eq!(position("subject-path: dist/*"), Some(attest + 2));
    assert!(!workflow.contains("continue-on-error"));
}

#[test]
fn the_site_is_deployed_after_the_release() {
    let workflow = workflow();
    let pages = job_lines(&workflow, "pages");
    assert!(
        pages.contains(&"needs: [publish]"),
        "the site lists the files of the published release: {pages:?}"
    );
    assert!(pages.contains(&"uses: ./.github/workflows/pages.yml"));
    // A called workflow has no more rights than its caller gives it.
    for permission in ["contents: read", "pages: write", "id-token: write"] {
        assert!(pages.contains(&permission), "pages needs {permission}");
    }
}

#[test]
fn the_site_can_be_called_and_launched_by_hand() {
    let workflow = pages_workflow();
    let triggers: Vec<&str> = workflow
        .lines()
        .skip_while(|line| *line != "on:")
        .skip(1)
        .take_while(|line| !line.is_empty())
        // The triggers themselves, not their settings.
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .map(str::trim)
        .collect();
    assert_eq!(triggers, ["workflow_call:", "workflow_dispatch:"]);
}

/// Returns the position of a line of the job, which must be there.
fn line_of(lines: &[&str], expected: &str) -> usize {
    lines
        .iter()
        .position(|line| *line == expected)
        .unwrap_or_else(|| panic!("missing `{expected}`: {lines:?}"))
}

#[test]
fn the_site_is_built_from_main_with_the_files_of_the_latest_release() {
    let workflow = pages_workflow();
    let repositories = job_lines(&workflow, "repositories");
    let find = line_of(
        &repositories,
        "tag=$(gh release view --json tagName --jq .tagName)",
    );
    let checkout = line_of(
        &repositories,
        "ref: refs/tags/${{ steps.release.outputs.tag }}",
    );
    let script = line_of(&repositories, "bash scripts/build-repos.sh");
    assert!(find < checkout && checkout < script);
    line_of(&repositories, "tag: ${{ steps.release.outputs.tag }}");

    let build = job_lines(&workflow, "build");
    line_of(&build, "needs: repositories");
    let checkout = line_of(&build, "ref: main");
    line_of(&build, "TAG: ${{ needs.repositories.outputs.tag }}");
    let data = line_of(&build, "run: npm run release-data -- \"$TAG\"");
    let site = line_of(&build, "run: npm run build");
    let download = line_of(&build, "name: package-repositories");
    let copy = line_of(&build, "run: cp -R dist/pages/. site/dist/");
    let upload = line_of(&build, "path: site/dist");
    assert!(checkout < data && data < site);
    // After the build, which empties site/dist, and before the upload.
    assert!(site < download && download < copy && copy < upload);
    assert!(!workflow.contains("continue-on-error"));
}

#[test]
fn the_repository_tools_are_installed_before_the_build() {
    let workflow = pages_workflow();
    let repositories = job_lines(&workflow, "repositories");
    let tools = line_of(
        &repositories,
        "sudo apt-get install --yes --no-install-recommends apt-utils createrepo-c rpm",
    );
    let script = line_of(&repositories, "bash scripts/build-repos.sh");
    assert!(tools < script);
}

#[test]
fn the_repositories_of_a_release_without_the_script_are_left_out() {
    let workflow = pages_workflow();
    let repositories = job_lines(&workflow, "repositories");
    let condition = line_of(&repositories, "if [[ -f scripts/build-repos.sh ]]; then");
    let built = line_of(&repositories, "echo \"built=true\" >> \"$GITHUB_OUTPUT\"");
    assert!(condition < built);
    line_of(&repositories, "built: ${{ steps.build.outputs.built }}");
    line_of(&repositories, "if: steps.build.outputs.built == 'true'");
    let build = job_lines(&workflow, "build");
    let guarded = build
        .iter()
        .filter(|line| **line == "if: needs.repositories.outputs.built == 'true'")
        .count();
    assert_eq!(guarded, 2, "the download and the copy: {build:?}");
}

#[test]
fn only_the_deployment_can_write_to_pages() {
    let workflow = pages_workflow();
    let build = job_lines(&workflow, "build");
    assert!(
        !build.iter().any(|line| line.ends_with(": write")),
        "{build:?}"
    );
    let deploy = job_lines(&workflow, "deploy");
    for expected in [
        "needs: build",
        "pages: write",
        "id-token: write",
        "name: github-pages",
    ] {
        assert!(deploy.contains(&expected), "deploy needs `{expected}`");
    }
    assert!(
        deploy
            .iter()
            .any(|line| line.starts_with("uses: actions/deploy-pages@"))
    );
}

#[test]
fn the_rpm_packages_are_signed_before_the_checksums() {
    let workflow = workflow();
    let publish = job_lines(&workflow, "publish");
    let position = |expected: &str| {
        publish
            .iter()
            .position(|line| *line == expected)
            .unwrap_or_else(|| panic!("publish must have `{expected}`"))
    };
    let tools = position("sudo apt-get install --yes --no-install-recommends rpm");
    let sign = position("run: scripts/sign-rpms.sh dist");
    let checksums = position("- name: Create checksums");
    assert!(tools < sign && sign < checksums);
    // The signature format follows the rpm of the runner.
    assert_eq!(
        job_runner(&workflow, "publish").as_deref(),
        Some("ubuntu-24.04")
    );
}

#[test]
fn only_the_signing_step_sees_the_repository_key() {
    let workflow = workflow();
    let secret = "REPO_GPG_PRIVATE_KEY: ${{ secrets.REPO_GPG_PRIVATE_KEY }}";
    // The signing step, and the workflow of the site, which signs the repositories.
    assert_eq!(workflow.matches("secrets.REPO_GPG_PRIVATE_KEY").count(), 2);
    assert!(job_lines(&workflow, "publish").contains(&secret));
    assert!(job_lines(&workflow, "pages").contains(&secret));

    let pages = pages_workflow();
    assert_eq!(pages.matches("secrets.REPO_GPG_PRIVATE_KEY").count(), 1);
    assert!(job_lines(&pages, "repositories").contains(&secret));
    // The job which runs the npm packages never sees the key.
    assert!(
        job_lines(&pages, "repositories")
            .iter()
            .all(|line| !line.contains("npm"))
    );
}

#[test]
fn the_tests_run_on_a_dev_build_and_the_binaries_are_stable() {
    let workflow = workflow();
    assert!(
        workflow
            .lines()
            .any(|line| line == "  GRAPHENE_CHANNEL: stable")
    );
    // The tests expect the folders of a dev build, such as `graphene-dev`.
    for job in ["linux", "macos"] {
        let lines = job_lines(&workflow, job);
        let test = line_of(&lines, "run: cargo test --locked");
        assert_eq!(
            lines[test - 2..test],
            ["env:", "GRAPHENE_CHANNEL: dev"],
            "{job}"
        );
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("GRAPHENE_CHANNEL:"))
                .count(),
            1,
            "{job}"
        );
    }
}

#[test]
fn the_published_binaries_optimize_the_whole_program() {
    let workflow = workflow();
    for job in ["linux", "macos"] {
        let lines = job_lines(&workflow, job);
        let build = lines
            .iter()
            .position(|line| line.starts_with("run: cargo build --release --locked"))
            .unwrap_or_else(|| panic!("{job} has no release build"));
        assert_eq!(
            lines[build - 4..build],
            [
                "env:",
                "CARGO_PROFILE_RELEASE_LTO: fat",
                "CARGO_PROFILE_RELEASE_CODEGEN_UNITS: 1",
                "CARGO_PROFILE_RELEASE_INCREMENTAL: false"
            ],
            "{job}"
        );
    }
}
