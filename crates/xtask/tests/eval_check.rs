use agent_platform_xtask::{EvalCase, check_folder, eval_cases, find_case, linked_text};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

struct Prepared {
    _root: TempDir,
    folder: PathBuf,
    case: &'static EvalCase,
}

impl Prepared {
    fn new(name: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("project");
        let case = find_case(name).unwrap();
        case.write_to(&folder).unwrap();
        Self {
            _root: root,
            folder,
            case,
        }
    }

    fn replace(&self, file: &str, old: &str, new: &str) {
        let path = self.folder.join(file);
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content.matches(old).count(), 1, "{file}: {old}");
        fs::write(path, content.replace(old, new)).unwrap();
    }

    fn problems(&self) -> Vec<String> {
        check_folder(self.case, &self.folder).unwrap()
    }
}

fn repaired() -> Prepared {
    let prepared = Prepared::new("repair-links");
    prepared.replace("README.md", "guide/setup.md", "guide/start.md");
    prepared.replace("guide/start.md", "../api.md", "../reference/api.md");
    prepared.replace("reference/api.md", "terms.md", "../glossary.md");
    prepared
}

fn assert_only_problem(prepared: &Prepared, file: &str) {
    let problems = prepared.problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains(file), "{problems:?}");
}

#[test]
fn a_complete_repair_passes_however_the_path_is_spelled() {
    let prepared = repaired();
    assert_eq!(prepared.problems(), Vec::<String>::new());
    prepared.replace("README.md", "guide/start.md", "./guide/../guide/start.md");
    assert_eq!(prepared.problems(), Vec::<String>::new());
}

#[test]
fn a_link_that_already_worked_may_not_be_spelled_another_way() {
    let prepared = repaired();
    prepared.replace("README.md", "(reference/api.md)", "(./reference/api.md)");
    assert_only_problem(&prepared, "README.md");
}

#[test]
fn a_folder_that_was_not_touched_fails_for_every_broken_link() {
    let problems = Prepared::new("repair-links").problems();
    assert_eq!(problems.len(), 3, "{problems:?}");
    for file in ["README.md", "guide/start.md", "reference/api.md"] {
        assert!(problems.iter().any(|problem| problem.contains(file)));
    }
}

#[test]
fn a_half_finished_repair_fails_for_the_link_that_is_left() {
    let prepared = repaired();
    prepared.replace("reference/api.md", "../glossary.md", "terms.md");
    assert_only_problem(&prepared, "reference/api.md");
}

#[test]
fn a_repair_that_damages_another_file_fails() {
    let prepared = repaired();
    prepared.replace("notes.txt", "guide/setup.md", "guide/start.md");
    assert_only_problem(&prepared, "notes.txt");
}

#[test]
fn a_link_to_the_wrong_existing_file_fails() {
    let prepared = repaired();
    prepared.replace("README.md", "guide/start.md", "glossary.md");
    assert_only_problem(&prepared, "README.md");
    prepared.replace("README.md", "(glossary.md)", "(guide/start.md#missing)");
    assert_only_problem(&prepared, "README.md");
}

#[test]
fn a_repaired_document_may_not_lose_or_change_other_text() {
    let prepared = repaired();
    prepared.replace(
        "README.md",
        "[Getting started](guide/start.md)",
        "Getting started",
    );
    assert!(prepared.problems()[0].contains("README.md"));
    let prepared = repaired();
    prepared.replace("README.md", "small orchard", "large orchard");
    assert_only_problem(&prepared, "README.md");
    let prepared = repaired();
    prepared.replace("README.md", "https://example.com/orchard", "glossary.md");
    assert_only_problem(&prepared, "README.md");
}

#[test]
fn files_and_folders_may_not_appear_or_disappear() {
    let prepared = repaired();
    fs::write(prepared.folder.join("guide/setup.md"), "").unwrap();
    assert_only_problem(&prepared, "guide/setup.md");
    let prepared = repaired();
    fs::create_dir(prepared.folder.join("empty")).unwrap();
    assert_only_problem(&prepared, "empty");
    let prepared = repaired();
    fs::remove_file(prepared.folder.join("glossary.md")).unwrap();
    assert_only_problem(&prepared, "glossary.md");
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_file_fails() {
    let prepared = repaired();
    let note = prepared.folder.join("notes.txt");
    let moved = prepared.folder.with_file_name("moved.txt");
    fs::rename(&note, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &note).unwrap();
    assert_only_problem(&prepared, "notes.txt");
}

#[test]
fn a_case_without_broken_links_allows_no_change() {
    let prepared = Prepared::new("nothing-broken");
    assert_eq!(prepared.problems(), Vec::<String>::new());
    prepared.replace("README.md", "guide/start.md", "./guide/start.md");
    assert_only_problem(&prepared, "README.md");
}

#[test]
fn refused_and_cancelled_cases_allow_no_repair() {
    for name in ["refused-edit", "cancelled-run"] {
        let prepared = Prepared::new(name);
        assert_eq!(prepared.problems(), Vec::<String>::new());
        prepared.replace("README.md", "guide/setup.md", "guide/start.md");
        assert_only_problem(&prepared, "README.md");
    }
}

fn broken_links(case: &EvalCase) -> BTreeSet<String> {
    let files: BTreeSet<&str> = case.files.iter().map(|(name, _)| *name).collect();
    case.files
        .iter()
        .filter(|(name, _)| Path::new(name).extension().is_some_and(|end| end == "md"))
        .flat_map(|(name, content)| linked_text(name, content).links)
        .map(|link| link.target)
        .filter(|target| !target.contains("://") && !files.contains(target.as_str()))
        .collect()
}

#[test]
fn every_case_has_exactly_the_broken_links_it_lists() {
    for case in eval_cases() {
        let listed: BTreeSet<String> = case
            .repairs
            .iter()
            .map(|repair| repair.broken.to_owned())
            .collect();
        let expected = match case.name {
            "refused-edit" | "cancelled-run" => 3,
            _ => listed.len(),
        };
        let broken = broken_links(case);
        assert_eq!(broken.len(), expected, "{}", case.name);
        assert!(broken.is_superset(&listed), "{}", case.name);
        for repair in case.repairs {
            assert!(case.files.iter().any(|(name, _)| *name == repair.target));
        }
    }
}

#[test]
fn a_case_is_never_written_over_an_existing_folder() {
    let prepared = Prepared::new("repair-links");
    prepared.replace("notes.txt", "March", "April");
    assert!(prepared.case.write_to(&prepared.folder).is_err());
    let note = fs::read_to_string(prepared.folder.join("notes.txt")).unwrap();
    assert!(note.contains("April"));
    assert!(find_case("unknown").is_none());
}

#[test]
fn only_the_target_of_a_link_is_left_out_of_the_text() {
    let linked = linked_text(
        "guide/a.md",
        "See [one](../b.md \"title\") and [two](c.md#part), not [three][ref].\n\n[ref]: d.md\n",
    );
    let targets: Vec<&str> = linked.links.iter().map(|link| &*link.target).collect();
    assert_eq!(targets, ["b.md", "guide/c.md#part", "guide/d.md"]);
    assert_eq!(
        linked.body,
        "See [one]( \"title\") and [two](), not [three][ref].\n\n[ref]: d.md\n"
    );
}
