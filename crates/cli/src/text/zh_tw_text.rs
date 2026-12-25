use super::{zh_tw_store_text::zh_tw_store_text, zh_tw_task_text::zh_tw_task_text};
use crate::prelude::*;
use agent_harness_openai::ModelFailure;
use std::env::consts::ARCH;

pub fn zh_tw_text(message: &Message) -> String {
    match message {
        Message::Help => format!(
            "用法：{APP_NAME} {COMMAND_RUN} <任務.json>\n      {APP_NAME} {COMMAND_STATUS} <任務編號>\n      {APP_NAME} {COMMAND_EVENTS} <任務編號> [已讀序號] [{OPTION_FOLLOW}]\n      {APP_NAME} {COMMAND_LIST} [上一頁最後的任務編號]\n      {APP_NAME} {COMMAND_RESULT} <任務編號>\n      {APP_NAME} {COMMAND_CANCEL} <任務編號>\n      {APP_NAME} {COMMAND_RESUME} <任務編號>\n      {APP_NAME} {COMMAND_INSTRUCT} <任務編號> <文字>\n      {APP_NAME} {COMMAND_DOCTOR} [模型服務網址]\n      {APP_NAME} {COMMAND_VERSION}\n{COMMAND_EVENTS} 每次最多 {EVENT_PAGE_SIZE} 筆，下一頁使用最後一筆的 seq 作已讀序號；加上 {OPTION_FOLLOW} 會持續輸出到任務結束。\n{COMMAND_LIST} 每次最多 {TASK_PAGE_SIZE} 個任務，最近更新的在前。\n{COMMAND_RESULT} 會印出任務寫入的檔案內容。\n{COMMAND_CANCEL} 可從另一個終端停止任務；已開始的寫入會先做完。\n{COMMAND_RESUME} 會接著做程序中途結束的任務，做完的步驟不會重做。\n{COMMAND_INSTRUCT} 可對還沒結束的任務補一段文字，模型在下一次請求時讀到。\n{COMMAND_DOCTOR} 會檢查 CPU、狀態資料夾與模型服務能不能用；不會送出模型請求。\n目前為開發入口，只連本機或 {SETTINGS_FILE} 列出的模型服務；不需人工批准，只有列在 allowed_tools 的工具會執行。尚非企業正式發布。"
        ),
        Message::StateDirEmpty => format!("{STATE_DIR_ENV} 不可為空"),
        Message::NoUserDataDir => format!("找不到使用者資料目錄，請設定 {STATE_DIR_ENV}"),
        Message::StateDirNotAbsolute => format!("{STATE_DIR_ENV} 必須是絕對路徑"),
        Message::StateDirCreateFailed => "無法建立任務資料目錄".into(),
        Message::StateDirMissing => "找不到任務資料目錄".into(),
        Message::StateDirNotPlain => "任務資料目錄必須是一般目錄，不可使用符號連結".into(),
        Message::StateDirTooOpen => format!(
            "任務資料目錄不可讓其他使用者存取，請設定權限為 {}",
            crate::state_dir::MODE_HINT
        ),
        Message::DatabaseNotPlain => "任務資料庫必須是一般檔案，不可使用符號連結".into(),
        Message::DatabaseHardLink => "任務資料庫不可使用硬連結".into(),
        Message::DatabaseUnreadable => "找不到或無法讀取任務資料庫".into(),
        Message::InvalidTaskId => "任務編號格式錯誤".into(),
        Message::InvalidEventPosition => "事件位置格式錯誤".into(),
        Message::OutputFailed => "無法輸出結果".into(),
        Message::TaskFileOpenFailed => "無法開啟任務檔".into(),
        Message::TaskFileReadFailed => "無法讀取任務檔".into(),
        Message::TaskFileTooLarge => format!("任務檔超過 {TASK_FILE_LIMIT_KIB} KiB"),
        Message::TaskFileInvalid => "任務 JSON 格式錯誤或包含未知欄位".into(),
        Message::EndpointRejected => format!(
            "不能使用這個模型入口：本機要寫明確的 IP；其他主機只能用 https，而且主機名稱要先列在狀態資料夾 {SETTINGS_FILE} 的 gateway_hosts；模型名稱不可空白，網址不得夾帶憑證或查詢參數"
        ),
        Message::SettingsInvalid(path) => format!(
            "無法使用設定檔：{}；它必須是 64 KiB 以內的一般檔案，內容只能有 gateway_hosts，而且每一項只寫主機名稱",
            path.display()
        ),
        Message::ApiKeyInvalid => format!("{API_KEY_ENV} 格式錯誤"),
        Message::ModelClientFailed => "無法建立模型連線；多半是這台電腦沒有系統憑證清單（用來確認網站身分）。Ubuntu 請執行 sudo apt install ca-certificates，再試一次".into(),
        Message::InterruptHandlerFailed => "無法接收停止要求，任務未啟動".into(),
        Message::WorkingDirUnavailable => "無法取得工作目錄".into(),
        Message::TaskRecordPoisoned => "任務紀錄狀態異常".into(),
        Message::TaskFilesChanged(path) => format!(
            "沒有接續任務，因為這個路徑和任務紀錄不符：{}；請還原（寫入失敗留下的檔案請移走）後再接續一次，或開新任務",
            path.display()
        ),
        Message::FolderRejected(path) => format!(
            "不能使用這個工作資料夾：{}；它必須是已存在、可讀取的資料夾，不能是連結，裡面不能有任務檔，也不能和狀態資料夾互相包含",
            path.display()
        ),
        Message::OutputRejected(path) => format!(
            "不能把成果寫到這裡：{}；狀態資料夾只放任務紀錄與設定，請換一個位置",
            path.display()
        ),
        Message::CpuMismatch(processor) => {
            format!("這個程式是給 {ARCH} 的 CPU，這台電腦是 {processor}；請改用對應的安裝檔")
        }
        Message::StateDirNotWritable => {
            "不能在任務資料目錄寫入檔案，請檢查資料夾權限與磁碟剩餘空間".into()
        }
        Message::GatewayCheckFailed(error) if error.failure == ModelFailure::KeyRejected => {
            format!("模型服務不接受金鑰，請檢查 {API_KEY_ENV}")
        }
        Message::GatewayCheckFailed(error) => format!(
            "模型服務沒有正常回應；請確認服務正在執行，而且網址包含 /v1（原始訊息：{error}）"
        ),
        Message::ChecksFailed => "有檢查沒通過，請依說明處理後再執行一次".into(),
        Message::Store(error) => zh_tw_store_text(error).into(),
        Message::Task(error) => zh_tw_task_text(error),
        Message::FinishUnconfirmed(error) => {
            format!("{}；任務結果未確認，請勿直接重跑", zh_tw_store_text(error))
        }
    }
}
