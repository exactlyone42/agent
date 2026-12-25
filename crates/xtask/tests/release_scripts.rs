#![cfg(target_os = "linux")]

#[path = "support/program_file.rs"]
mod program_file;

use program_file::write_program;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

const PROGRAM: &str = "agent-platform";
const CHECKSUMS: &str = "SHA256SUMS";
const SIGNATURE: &str = "SHA256SUMS.sig";
const INSTALLER: &str = "install.sh";
const OLD_PROGRAM: &str = "the old program";
const WORKING_PROGRAM: &str = r#"printf '{"name":"agent-platform"}\n'"#;

const BUILD: &str = r#"
printf '%s\n' "$*" > "$TEST_ROOT/build-arguments.txt"
printf '%s\n' "$CARGO_ENCODED_RUSTFLAGS" > "$TEST_ROOT/build-flags.txt"
pwd > "$TEST_ROOT/build-folder.txt"
[ -f "$TEST_ROOT/program" ] || exit 7
mkdir -p "$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release"
cp -p "$TEST_ROOT/program" "$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/agent-platform"
"#;

fn scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts")
        .canonicalize()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn halve(path: &Path) {
    let bytes = fs::read(path).unwrap();
    fs::write(path, &bytes[..bytes.len() / 2]).unwrap();
}

struct Bench {
    root: TempDir,
}

impl Bench {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in ["tools", "home"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        let bench = Self { root };
        write_program(&bench.path("tools/cargo"), BUILD);
        let created = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "release", "-f"])
            .arg(bench.path("key"))
            .status()
            .unwrap();
        assert!(created.success());
        bench
    }

    fn released(script: &str) -> Self {
        let bench = Self::new();
        write_program(&bench.path("program"), script);
        let packaged = bench.package("key.pub");
        assert!(packaged.status.success(), "{}", text(&packaged.stderr));
        bench
    }

    fn updating(script: &str) -> Self {
        let bench = Self::released(script);
        fs::create_dir_all(bench.path("home/.local/bin")).unwrap();
        fs::write(bench.installed(), OLD_PROGRAM).unwrap();
        bench
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn release(&self, name: &str) -> PathBuf {
        self.path("release").join(name)
    }

    fn installed(&self) -> PathBuf {
        self.path("home/.local/bin").join(PROGRAM)
    }

    fn command(&self, program: &str) -> Command {
        let tools = self.path("tools");
        let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
        let mut command = Command::new(program);
        command
            .env("HOME", self.path("home"))
            .env("PATH", path)
            .env("TEST_ROOT", self.root.path())
            .env("AGENT_LANG", "en")
            .env_remove("SSH_AUTH_SOCK");
        command
    }

    fn package(&self, key: &str) -> Output {
        self.command("sh")
            .arg(scripts().join("package.sh"))
            .args([self.path(key), self.path("release")])
            .output()
            .unwrap()
    }

    fn install(&self) -> Output {
        self.command("sh")
            .arg(self.release(INSTALLER))
            .output()
            .unwrap()
    }

    fn assert_refused(&self, output: &Output, reason: &str) {
        assert_eq!(output.status.code(), Some(1), "{reason}: {output:?}");
        assert!(text(&output.stderr).contains(reason), "{output:?}");
        self.assert_old_program();
    }

    fn assert_old_program(&self) {
        assert_eq!(fs::read_to_string(self.installed()).unwrap(), OLD_PROGRAM);
        self.assert_nothing_left();
    }

    fn assert_nothing_left(&self) {
        let names: Vec<_> = fs::read_dir(self.path("home/.local/bin"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [PROGRAM]);
    }
}

#[test]
fn a_signed_release_installs_for_the_current_user() {
    let bench = Bench::released(WORKING_PROGRAM);
    let output = bench.install();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read(bench.installed()).unwrap(),
        fs::read(bench.path("program")).unwrap()
    );
    let installed = fs::metadata(bench.installed()).unwrap();
    assert_eq!(installed.permissions().mode() & 0o777, 0o755);
    bench.assert_nothing_left();
    let next = text(&output.stdout);
    let full_command = format!("{} doctor", bench.installed().display());
    assert!(next.contains(&full_command), "{next}");
}

#[test]
fn a_new_release_replaces_the_old_program() {
    let bench = Bench::updating(WORKING_PROGRAM);
    assert!(bench.install().status.success());
    assert_eq!(
        fs::read(bench.installed()).unwrap(),
        fs::read(bench.path("program")).unwrap()
    );
    bench.assert_nothing_left();
}

#[test]
fn a_changed_byte_is_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let program = bench.release(PROGRAM);
    let mut bytes = fs::read(&program).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&program, bytes).unwrap();
    bench.assert_refused(&bench.install(), "checksum");
}

#[test]
fn a_release_signed_by_someone_else_is_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let stranger = Bench::released(WORKING_PROGRAM);
    for name in [PROGRAM, CHECKSUMS, SIGNATURE] {
        fs::copy(stranger.release(name), bench.release(name)).unwrap();
    }
    bench.assert_refused(&bench.install(), "signature");
}

#[test]
fn new_checksums_without_a_new_signature_are_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let stranger = Bench::released("exit 0");
    for name in [PROGRAM, CHECKSUMS] {
        fs::copy(stranger.release(name), bench.release(name)).unwrap();
    }
    bench.assert_refused(&bench.install(), "signature");
}

#[test]
fn a_partial_download_is_refused() {
    for (name, reason) in [
        (PROGRAM, "checksum"),
        (CHECKSUMS, "signature"),
        (SIGNATURE, "signature"),
    ] {
        let bench = Bench::updating(WORKING_PROGRAM);
        halve(&bench.release(name));
        bench.assert_refused(&bench.install(), reason);
        fs::remove_file(bench.release(name)).unwrap();
        bench.assert_refused(&bench.install(), &format!("{name} is missing"));
    }
}

#[test]
fn an_installer_without_a_release_key_is_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    fs::copy(scripts().join(INSTALLER), bench.release(INSTALLER)).unwrap();
    bench.assert_refused(&bench.install(), "signature");
}

#[test]
fn another_kind_of_computer_is_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let output = bench
        .command("setarch")
        .args(["i686", "sh"])
        .arg(bench.release(INSTALLER))
        .output()
        .unwrap();
    bench.assert_refused(&output, "Linux x86_64");
}

#[test]
fn a_computer_without_the_signature_tool_is_told_what_to_install() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let few_tools = bench.path("few-tools");
    fs::create_dir(&few_tools).unwrap();
    for name in ["dirname", "tr", "uname"] {
        symlink(Path::new("/usr/bin").join(name), few_tools.join(name)).unwrap();
    }
    let output = bench
        .command("/usr/bin/sh")
        .arg(bench.release(INSTALLER))
        .env("PATH", few_tools)
        .output()
        .unwrap();
    bench.assert_refused(&output, "openssh-client");
}

#[test]
fn a_program_that_cannot_start_keeps_the_old_one() {
    let bench = Bench::updating("exit 1");
    bench.assert_refused(&bench.install(), "Ubuntu 24.04");
}

#[test]
fn an_interrupted_installation_keeps_the_old_program() {
    let bench = Bench::updating("kill -TERM \"$PPID\"");
    assert_eq!(bench.install().status.code(), Some(1));
    bench.assert_old_program();
}

#[test]
fn a_folder_that_cannot_be_written_is_refused() {
    let bench = Bench::updating(WORKING_PROGRAM);
    let folder = bench.path("home/.local/bin");
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
    let output = bench.install();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    bench.assert_refused(&output, "cannot write");
}

#[test]
fn a_folder_in_the_place_of_the_program_is_kept() {
    let bench = Bench::released(WORKING_PROGRAM);
    let inside = bench.installed().join("inside");
    fs::create_dir_all(&inside).unwrap();
    let output = bench.install();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(text(&output.stderr).contains("cannot write"), "{output:?}");
    assert!(inside.is_dir());
    bench.assert_nothing_left();
}

#[test]
fn the_installer_follows_the_language_of_the_program() {
    let bench = Bench::released(WORKING_PROGRAM);
    halve(&bench.release(PROGRAM));
    let output = bench
        .command("sh")
        .arg(bench.release(INSTALLER))
        .env_remove("AGENT_LANG")
        .env("LC_ALL", "zh_TW.UTF-8")
        .output()
        .unwrap();
    assert!(text(&output.stderr).contains("校驗碼"), "{output:?}");
}

#[test]
fn packaging_builds_from_locked_sources_without_the_home_path() {
    let bench = Bench::released(WORKING_PROGRAM);
    let read = |name| fs::read_to_string(bench.path(name)).unwrap();
    assert_eq!(
        read("build-arguments.txt"),
        "build --release --locked -p agent-platform --target x86_64-unknown-linux-gnu\n"
    );
    let home = bench.path("home").display().to_string();
    assert_eq!(
        read("build-flags.txt"),
        format!("--remap-path-prefix={home}=/build\n")
    );
    let repo = scripts().parent().unwrap().display().to_string();
    assert_eq!(read("build-folder.txt"), format!("{repo}\n"));
}

#[test]
fn packaging_keeps_a_folder_that_already_exists() {
    let bench = Bench::released(WORKING_PROGRAM);
    let before = fs::read(bench.release(SIGNATURE)).unwrap();
    assert!(!bench.package("key.pub").status.success());
    assert_eq!(fs::read(bench.release(SIGNATURE)).unwrap(), before);
}

#[test]
fn packaging_takes_only_a_public_key_file() {
    let bench = Bench::new();
    write_program(&bench.path("program"), WORKING_PROGRAM);
    let output = bench.package("key");
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("usage"), "{output:?}");
    assert!(!bench.path("release").exists());
}

#[test]
fn packaging_without_a_build_has_no_installer() {
    let bench = Bench::new();
    assert!(!bench.package("key.pub").status.success());
    assert!(bench.path("build-arguments.txt").exists());
    assert!(!bench.release(INSTALLER).exists());
}

#[test]
fn packaging_without_a_signature_has_no_installer() {
    let bench = Bench::new();
    write_program(&bench.path("program"), WORKING_PROGRAM);
    fs::remove_file(bench.path("key")).unwrap();
    assert!(!bench.package("key.pub").status.success());
    assert!(bench.release(CHECKSUMS).exists());
    assert!(!bench.release(INSTALLER).exists());
}
