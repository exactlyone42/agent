# P01 核心迴圈與批准紀錄

母檔：../agent-platform.loop.md。對應圖上框：agent-harness、工具允許清單、任務紀錄檔。細節見 docs/design/mortal-agent.md、docs/design/agent-method.md。

## 目標

自寫 agent-harness 的行為完整且可證明：工具壞參數、取消、重啟都有確定結果；工具意圖與回執只寫進任務紀錄檔。

## 子任務

| id  | 做什麼                                                                               | 驗收                                       | 狀態    |
| --- | ------------------------------------------------------------------------------------ | ------------------------------------------ | ------- |
| H1  | 定案 docs/design/mortal-agent.md 第四節 harness 取捨表（並修表內「任務資料庫」舊字） | 採文件建議值（使用者可改）；取捨寫入文件   | PENDING |
| H2  | 壞工具參數改為回報模型，不中止任務                                                   | 失敗測試先紅後綠；openai `read_reply` 同步 | PENDING |
| H3  | 呼叫與結果配對；停止原因列舉                                                         | 缺結果、重複結果、錯配都有測試             | PENDING |
| H4  | 取消後延遲工具不能再寫入                                                             | 取消競爭測試；取消後無寫入                 | PENDING |
| H5  | 兩個程序搶同一任務、崩潰於工具前後的恢復                                             | 雙程序測試；崩潰注入；未知副作用不盲重送   | PENDING |
| H6  | 同題比較 Codex 與自寫 harness，列版本、授權、選用原因                                | docs 有比較表與原始輸出                    | PENDING |
| H7  | Windows 路徑與程序取消缺口（記錄在 mutation-equivalents.md）                         | 在 Windows 實機跑通或明列阻擋              | PENDING |
| H8  | 事件加 `schema_version`、固定錯誤代碼                                                | 契約文件與測試                             | PENDING |

## 完成條件

固定假模型回應的允許、拒絕、錯參數、串流、取消、重啟都有結果；任一安全條件不過則不算完成。
