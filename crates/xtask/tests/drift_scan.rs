use agent_platform_xtask::{
    CandidateKind, dead_references, parse_log, referenced_paths, scan_candidates,
};
use std::collections::BTreeMap;

const DAY: u64 = 86_400;

fn files(entries: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
    entries
        .iter()
        .map(|(path, text)| ((*path).to_string(), text.as_bytes().to_vec()))
        .collect()
}

fn times(entries: &[(&str, u64)]) -> BTreeMap<String, u64> {
    entries
        .iter()
        .map(|(path, seconds)| ((*path).to_string(), *seconds))
        .collect()
}

#[test]
fn log_keeps_the_newest_time_of_each_path() {
    let parsed = parse_log("@300\na.md\nb.md\n\n@200\na.md\n@100\nc.md\n");
    assert_eq!(parsed.get("a.md"), Some(&300));
    assert_eq!(parsed.get("b.md"), Some(&300));
    assert_eq!(parsed.get("c.md"), Some(&100));
}

#[test]
fn backtick_paths_and_links_are_found_with_line_numbers() {
    let text = "intro\nsee `crates/agent/src/lib.rs:12` and [x](../../crates/cli/Cargo.toml)\n";
    let found = referenced_paths("docs/design/a.md", text);
    assert!(found.contains(&(2, "crates/agent/src/lib.rs".to_string())));
    assert!(found.contains(&(2, "crates/cli/Cargo.toml".to_string())));
}

#[test]
fn urls_anchors_commands_and_escapes_are_not_paths() {
    let text = "`cargo xtask gate` [a](https://x.dev/a.md) [b](#top) `../crates/a.rs` `/etc/passwd` `src/lib.rs`\n";
    assert!(referenced_paths("docs/a.md", text).is_empty());
}

#[test]
fn missing_path_is_a_dead_reference_and_existing_ones_are_not() {
    let tracked = files(&[
        (
            "docs/a.md",
            "`crates/agent/src/lib.rs` `crates/gone/x.rs` `crates/agent/src`\n",
        ),
        ("crates/agent/src/lib.rs", "fn a() {}"),
    ]);
    let found = dead_references(&tracked);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].subject, "crates/gone/x.rs");
    assert_eq!(found[0].line, 1);
    assert_eq!(found[0].kind, CandidateKind::DeadReference);
}

#[test]
fn records_and_loops_are_not_reviewed() {
    let tracked = files(&[
        ("loops/t1.md", "`crates/gone/x.rs`\n"),
        ("docs/run-history/a.md", "`crates/gone/x.rs`\n"),
        ("docs/standards/records.md", "`crates/gone/x.rs`\n"),
    ]);
    assert!(dead_references(&tracked).is_empty());
}

#[test]
fn doc_far_behind_its_code_is_flagged_and_near_one_is_not() {
    let tracked = files(&[
        ("docs/a.md", "`crates/agent/src/lib.rs`\n"),
        ("crates/agent/src/lib.rs", "fn a() {}"),
    ]);
    let behind = times(&[
        ("docs/a.md", 100),
        ("crates/agent/src/lib.rs", 100 + 31 * DAY),
    ]);
    let found = scan_candidates(&tracked, &behind);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, CandidateKind::DocBehindCode);
    let near = times(&[
        ("docs/a.md", 100),
        ("crates/agent/src/lib.rs", 100 + 29 * DAY),
    ]);
    assert!(scan_candidates(&tracked, &near).is_empty());
}

#[test]
fn doc_newer_than_its_code_is_not_flagged() {
    let tracked = files(&[
        ("docs/a.md", "`crates/agent/src/lib.rs`\n"),
        ("crates/agent/src/lib.rs", "fn a() {}"),
    ]);
    let fresh = times(&[
        ("docs/a.md", 100 + 90 * DAY),
        ("crates/agent/src/lib.rs", 100),
    ]);
    assert!(scan_candidates(&tracked, &fresh).is_empty());
}

#[test]
fn current_diagram_behind_code_is_flagged_and_marked_program_only() {
    let diagram = "docs/diagrams/current-class-diagram.pdf";
    let tracked = files(&[(diagram, "pdf"), ("crates/agent/src/lib.rs", "fn a() {}")]);
    let behind = times(&[(diagram, 100), ("crates/agent/src/lib.rs", 100 + 15 * DAY)]);
    let found = scan_candidates(&tracked, &behind);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, CandidateKind::DiagramBehindCode);
    assert!(!found[0].kind.needs_ai());
    let near = times(&[(diagram, 100), ("crates/agent/src/lib.rs", 100 + 10 * DAY)]);
    assert!(scan_candidates(&tracked, &near).is_empty());
}

fn next_day((year, month, day): (u64, u64, u64)) -> (u64, u64, u64) {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day < length {
        return (year, month, day + 1);
    }
    if month < 12 {
        return (year, month + 1, 1);
    }
    (year + 1, 1, 1)
}

#[test]
fn every_day_for_eight_centuries_matches_the_calendar() {
    let mut date = (1970, 1, 1);
    for days in 0..300_000 {
        let expected = format!("{:04}{:02}{:02}-000000", date.0, date.1, date.2);
        assert_eq!(agent_platform_xtask::civil_date(days * DAY), expected);
        date = next_day(date);
    }
}

#[test]
fn time_of_day_is_split_into_hours_minutes_and_seconds() {
    let seconds = DAY + 13 * 3_600 + 24 * 60 + 35;
    assert_eq!(agent_platform_xtask::civil_date(seconds), "19700102-132435");
}

#[test]
fn each_candidate_kind_has_its_own_description() {
    let dead = CandidateKind::DeadReference.describe();
    assert!(dead.contains("not tracked"));
    let doc = CandidateKind::DocBehindCode.describe();
    assert!(doc.contains("long before code it refers to"));
    let diagram = CandidateKind::DiagramBehindCode.describe();
    assert!(diagram.starts_with("the diagram"));
}

#[test]
fn only_a_numeric_suffix_is_read_as_a_line_number() {
    assert!(referenced_paths("docs/a.md", "`crates/a.rs:abc` `crates/b.rs:`").is_empty());
    assert_eq!(
        referenced_paths("docs/a.md", "`crates/c.rs:7`"),
        [(1, "crates/c.rs".to_string())]
    );
}

#[test]
fn a_gap_of_exactly_the_limit_is_not_yet_behind() {
    let tracked = files(&[
        ("docs/a.md", "`crates/agent/src/lib.rs`\n"),
        ("docs/diagrams/current-class-diagram.pdf", "p"),
        ("crates/agent/src/lib.rs", "fn a() {}"),
    ]);
    let at = |doc_days: u64, diagram_days: u64| {
        times(&[
            ("docs/a.md", 100 * DAY - doc_days * DAY),
            (
                "docs/diagrams/current-class-diagram.pdf",
                100 * DAY - diagram_days * DAY,
            ),
            ("crates/agent/src/lib.rs", 100 * DAY),
        ])
    };
    assert!(scan_candidates(&tracked, &at(30, 14)).is_empty());
    assert_eq!(scan_candidates(&tracked, &at(30, 15)).len(), 1);
    assert_eq!(scan_candidates(&tracked, &at(31, 14)).len(), 1);
}

#[test]
fn history_is_read_from_git_and_a_plain_directory_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    assert!(agent_platform_xtask::last_changed(root).is_err());
    std::fs::write(root.join("a.md"), "a").unwrap();
    let steps: [&[&str]; 3] = [
        &["init", "-q"],
        &["add", "."],
        &[
            "-c",
            "user.email=t@example.com",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "i",
        ],
    ];
    for arguments in steps {
        let status = std::process::Command::new("git")
            .args(arguments)
            .current_dir(root)
            .env("GIT_COMMITTER_DATE", "@300000000 +0000")
            .status()
            .unwrap();
        assert!(status.success());
    }
    assert_eq!(
        agent_platform_xtask::last_changed(root).unwrap(),
        times(&[("a.md", 300_000_000)])
    );
}
