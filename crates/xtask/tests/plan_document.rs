use agent_platform_xtask::{Outcome, Task, XtaskError};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const TEMPLATE: &str =
    r#"<section class="page">one</section>{{generated}}<main>{{canonical}}</main>"#;
const ARCHITECTURE: &str = "## 部件責任與替換驗收\n\n| 部件 | 責任 |\n| --- | --- |\n| 核心 | 迴圈 |\n\n## 整體完整性檢查\n\n| 不該出現 | x |\n";
const PLAN: &str =
    "[內部](docs/a.md#b) [錨點](#top) [外部](https://example.com/x)\n\n| 欄 |\n| --- |\n| 值 |\n";
const FIELDS: [&str; 7] = [
    "階段",
    "前置",
    "操作",
    "通過",
    "失敗對照",
    "證據",
    "AI／真人",
];

fn card(number: usize) -> String {
    let fields: String = FIELDS
        .iter()
        .map(|key| format!("- {key}：{key}<{number}>\n"))
        .collect();
    format!("### A{number:02}｜案例 & {number}\n\n{fields}\n")
}

fn evaluation(count: usize) -> String {
    let cards: String = (1..=count).map(card).collect();
    format!(
        "{cards}## 故障清單與可觀測的結果\n\n| 故障 |\n| --- |\n| F01 |\n\n## 報表與回歸\n\n不該出現\n"
    )
}

fn root(evaluation: &str) -> TempDir {
    let directory = tempfile::tempdir().expect("temporary directory");
    for (name, content) in [
        ("scripts/diagrams/PLAN.html", TEMPLATE),
        ("docs/diagrams/.keep", ""),
        ("docs/design/architecture.md", ARCHITECTURE),
        ("docs/research/evaluation.md", evaluation),
        ("PLAN.md", PLAN),
    ] {
        let path = directory.path().join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, content).expect("file");
    }
    directory
}

fn render(root: &Path) -> Result<Outcome, XtaskError> {
    Task::parse(Some("plan")).expect("plan task").run(root)
}

#[test]
fn plan_document_holds_every_part() {
    let directory = root(&evaluation(36));
    assert_eq!(render(directory.path()).expect("render"), Outcome::Passed);
    let html = fs::read_to_string(directory.path().join("docs/diagrams/PLAN.html")).expect("html");
    let resolved = fs::canonicalize(directory.path()).expect("root");

    for part in [
        r#"id="contracts-1"><h1>部件契約 1｜"#,
        "<th>部件</th><th>責任</th>",
        "<td>核心</td><td>迴圈</td>",
        r#"id="cases-1"><h1>驗收操作卡｜A01–A04</h1>"#,
        r#"id="cases-9"><h1>驗收操作卡｜A33–A36</h1>"#,
        "A01｜案例 &amp; 1",
        r#"<div class="state">階段&lt;1&gt;</div>"#,
        "<p><b>AI／真人：</b>AI／真人&lt;36&gt;</p>",
        r#"<div class="foot">2｜"#,
        r#"<div class="foot">12｜"#,
        r#"id="faults""#,
        "<td>F01</td>",
        r##"href="#top""##,
        r#"href="https://example.com/x""#,
        "<td>值</td>",
    ] {
        assert!(html.contains(part), "{part}");
    }
    assert!(html.contains(&format!(r#"href="{}/docs/a.md#b""#, resolved.display())));
    assert!(!html.contains("不該出現"));
    assert!(!html.contains("{{"));
}

#[test]
fn a_missing_card_is_rejected() {
    let directory = root(&evaluation(35));
    assert!(matches!(
        render(directory.path()),
        Err(XtaskError::PlanSource("docs/research/evaluation.md"))
    ));
    assert!(!directory.path().join("docs/diagrams/PLAN.html").exists());
}

#[test]
fn a_missing_field_is_rejected() {
    let broken = evaluation(36).replace("- 證據：證據<7>\n", "");
    let directory = root(&broken);
    assert!(matches!(
        render(directory.path()),
        Err(XtaskError::PlanSource("證據"))
    ));
}

#[test]
fn a_missing_section_is_rejected() {
    let broken = evaluation(36).replace("## 故障清單與可觀測的結果", "## 其他");
    let directory = root(&broken);
    assert!(matches!(
        render(directory.path()),
        Err(XtaskError::PlanSource("## 故障清單與可觀測的結果"))
    ));
}

#[test]
fn page_numbers_run_in_order() {
    let directory = root(&evaluation(36));
    let row = "| 核心 | 迴圈 |\n";
    let rows = ARCHITECTURE.replace(row, &row.repeat(8));
    let template = format!(r#"<section class="page">zero</section>{TEMPLATE}"#);
    fs::write(directory.path().join("docs/design/architecture.md"), rows).expect("rows");
    fs::write(
        directory.path().join("scripts/diagrams/PLAN.html"),
        template,
    )
    .expect("template");

    assert_eq!(render(directory.path()).expect("render"), Outcome::Passed);
    let html = fs::read_to_string(directory.path().join("docs/diagrams/PLAN.html")).expect("html");
    let numbers: Vec<usize> = html
        .split(r#"<div class="foot">"#)
        .filter_map(|rest| rest.split_once('｜')?.0.parse().ok())
        .collect();
    assert_eq!(numbers, (3..=14).collect::<Vec<usize>>());
}

#[test]
fn a_heading_without_a_number_is_not_a_card() {
    let directory = root(&format!("### Abc｜說明\n\n{}", evaluation(36)));
    assert_eq!(render(directory.path()).expect("render"), Outcome::Passed);
}
