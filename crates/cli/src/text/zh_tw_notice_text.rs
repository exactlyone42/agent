use crate::prelude::*;

pub fn zh_tw_notice_text(notice: &Notice<'_>) -> String {
    match notice {
        Notice::StatusMayBeStale => {
            "這是最後保存的狀態，不能確認程序仍在執行；請先核對成果，不要直接重跑。".into()
        }
        Notice::TaskStarted(task_id) => format!("任務編號：{task_id}"),
        Notice::TaskCancelled => "已停止本機任務；已建立的成果會保留，請核對後再接續。".into(),
        Notice::ToolNotAllowed(name) => {
            format!("工具 {name} 不在 allowed_tools，沒有執行。")
        }
    }
}
