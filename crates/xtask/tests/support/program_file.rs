use std::fs;
use std::path::Path;
use std::process::Command;

pub fn write_program(program: &Path, script: &str) {
    let source = program.with_extension("source");
    fs::write(&source, format!("#!/bin/sh\n{script}\n")).unwrap();
    let copied = Command::new("install")
        .args(["-m", "755"])
        .args([source.as_path(), program])
        .status()
        .unwrap();
    assert!(copied.success());
    fs::remove_file(source).unwrap();
}
