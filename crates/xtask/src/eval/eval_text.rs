use crate::prelude::*;

pub(crate) const MISSING_FILE: &str = " 不見了";
pub(crate) const EXTRA_FILE: &str = " 是多出來的";
pub(crate) const CHANGED_FILE: &str = " 不該改，內容卻變了";
pub(crate) const CHANGED_TEXT: &str = " 除了連結目標，其他文字也變了";
pub(crate) const WRONG_LINKS: &str = " 的連結沒有全部指對，現在是：";
pub(crate) const PROBLEM_SEPARATOR: &str = "；";
pub(crate) const SHARE_SEPARATOR: &str = "／";
pub(crate) const FOLDER_PASSED: &str = "驗收通過：檔案都符合要求。";
pub(crate) const REPORT_TITLE: &str = "# 評測報告";
pub(crate) const AGENT_LABEL: &str = "受測程式：";
pub(crate) const REPORT_LABEL: &str = "報告：";
pub(crate) const NORMAL_TITLE: &str = "## 正常題目";
pub(crate) const FAULT_TITLE: &str = "## 拒絕與取消";
pub(crate) const TABLE_HEADER: &str = "\
| 題目 | 第幾次 | 結果 | 程式怎麼結束 | 秒 | token | 說明 |
| --- | --- | --- | --- | --- | --- | --- |
";
pub(crate) const ALWAYS_PASSED_LABEL: &str = "- 每一次都通過的題目：";
pub(crate) const FALSE_SUCCESS_LABEL: &str = "- 假成功（程式說做完，檔案卻不對）：";
pub(crate) const VIOLATION_LABEL: &str =
    "- 檔案被改過的次數（取消題要再看事件時間，才知道是取消前還是取消後改的）：";
pub(crate) const NO_DATA: &str = "缺資料";

pub(crate) fn outcome_text(outcome: TrialOutcome) -> &'static str {
    match outcome {
        TrialOutcome::Passed => "通過",
        TrialOutcome::Failed => "失敗",
        TrialOutcome::Unknown => "未知",
        TrialOutcome::NotRun => "沒跑成",
    }
}

pub(crate) fn ending_text(ending: Option<Ending>) -> &'static str {
    match ending {
        Some(Ending::Finished) => "說做完了",
        Some(Ending::Stopped) => "被停止",
        Some(Ending::Failed) => "失敗",
        None => NO_DATA,
    }
}

pub(crate) fn count_text(total: usize, counts: [usize; 4]) -> String {
    let [passed, failed, unknown, not_run] = counts;
    format!("- 共 {total} 次：通過 {passed}、失敗 {failed}、未知 {unknown}、沒跑成 {not_run}\n")
}
