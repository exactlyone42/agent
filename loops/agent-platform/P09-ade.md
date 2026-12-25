# P09 桌面 ADE

母檔：../agent-platform.loop.md。依賴 P04。程式在另一個 repo agent-ade；本 repo 只提供 CLI、核心與有版本號的事件契約。不做完整 IDE，不改純 Web。

## 子任務

| id  | 做什麼                                              | 驗收                 | 狀態    |
| --- | --------------------------------------------------- | -------------------- | ------- |
| D1  | 本 repo：事件契約定版（版本號、相容規則、文件）     | 第二個 Client 讀得懂 | DONE    |
| D2  | agent-ade：工作區、任務、事件顯示（子程序呼叫 CLI） | 真視窗               | WAITING |
| D3  | 被拒的工具與原因、差異、成果                        | 成功、拒絕、停止     | WAITING |
| D4  | CLI 建立任務後桌面接續；雙入口搶同任務被拒          | 兩種入口測試         | WAITING |
| D5  | 事件丟失補讀、關窗、斷線、舊按鈕與核心版本不符      | 反例全處理           | WAITING |
| D6  | 三平台桌面包                                        | 乾淨機安裝           | WAITING |
| D7  | 依五個試用任務決定維持 ADE、整合編輯器或另做 IDE    | 使用者決定           | WAITING |

D1：契約 1.9 由 agent-ade 讀 16 份樣本逐欄比對。D2：Linux 真視窗已過（agent-ade `docs/evidence/D02`、`D03`），缺 Windows 與 macOS 實機。D3：Linux 真視窗已過（agent-ade `docs/evidence/D04`、`D05`），缺 Windows 與 macOS 實機。D4：Linux 真視窗已過（agent-ade `docs/evidence/D04`），缺 Windows 與 macOS 實機。D5：Linux 真視窗已過（agent-ade `docs/evidence/D08`），缺 Windows 與 macOS 實機。D6：Linux 乾淨機已裝過並升級過（agent-ade `docs/evidence/D07`），缺 Windows 與 macOS 實機、正式發布金鑰與驗收人。

## 完成條件

D1–D6 完成；D7 由使用者決定，不先開發 IDE。
