use std::path::Path;
use std::process::Command;

pub(crate) fn set_access_rules(path: &Path, change: &[&str]) {
    let status = Command::new("setfacl").args(change).arg(path).status();
    assert!(status.expect("run setfacl").success(), "setfacl failed");
}
