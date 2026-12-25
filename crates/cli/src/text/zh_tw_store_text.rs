use crate::prelude::*;

pub fn zh_tw_store_text(error: &StoreError) -> &'static str {
    match error {
        StoreError::Database(_) => "無法保存或讀取任務紀錄",
        StoreError::Incompatible => "任務資料庫版本或設定不相容",
        StoreError::Backup(_) => {
            "升級任務資料庫前的備份沒有做好或沒有通過核對，所以沒有升級，舊紀錄沒有變更；請確認磁碟空間後再試一次"
        }
        StoreError::NotFound => "找不到任務",
        StoreError::Conflict => "任務紀錄已變動，不可用舊狀態保存結果或重複執行",
        StoreError::Busy => "另一個程序正在執行這個任務；請等它結束，或先停止它",
        StoreError::Lock(_) => {
            "無法建立或檢查任務的鎖檔，所以不能確認有沒有別的程序在執行；請確認狀態資料夾裡的 locks 是可讀寫的資料夾"
        }
        StoreError::TooManyTasks => {
            "同時執行的任務已經到上限（4 個），這次沒有開始；請等其中一個結束後再試"
        }
        StoreError::Finished => "任務已經結束，不能再接續或補充",
        StoreError::OutcomeUnknown => {
            "任務停止時正在寫入，不能確定有沒有寫完，所以不會自動重做；請核對紀錄與成果"
        }
        StoreError::NotResumable => "這個任務沒有本版本讀得懂的對話紀錄，不能接續；請開新任務",
        StoreError::InvalidCursor => "事件位置不可小於零",
        StoreError::InvalidSpec => "任務規格不符合限制，不能繼續執行",
        StoreError::InvalidToolCall => "工具名稱或參數不符合限制",
    }
}
