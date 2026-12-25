use crate::output::CheckName;
use crate::prelude::*;

pub fn zh_tw_notice_text(notice: &Notice<'_>) -> String {
    match notice {
        Notice::TaskInterrupted => format!(
            "任務已中斷：執行它的程序已經結束，但沒有存下結果；可用 {COMMAND_RESUME} 接續，不要直接重跑。"
        ),
        Notice::TaskStarted(task_id) => format!("任務編號：{task_id}"),
        Notice::TaskCancelled => "已停止本機任務；已建立的成果會保留，請核對後再開新任務。".into(),
        Notice::CancelUnconfirmed => {
            "已送出停止要求，但還沒確認任務已停止；請稍後用 status 查看。".into()
        }
        Notice::ToolNotAllowed(name) => {
            format!("工具 {name} 不在 allowed_tools，沒有執行。")
        }
        Notice::CheckPassed(name) => format!("{}：通過", label(*name)),
        Notice::CheckFailed(name, reason) => format!("{}：沒通過。{reason}", label(*name)),
        Notice::GatewaySkipped => format!(
            "模型服務：沒有檢查；要檢查請在指令後面加網址，例如 {APP_NAME} {COMMAND_DOCTOR} http://127.0.0.1:8080/v1"
        ),
    }
}

fn label(name: CheckName) -> &'static str {
    match name {
        CheckName::Cpu => "CPU",
        CheckName::StateFolder => "狀態資料夾",
        CheckName::Gateway => "模型服務",
    }
}
