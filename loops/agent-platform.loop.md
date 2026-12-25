# Agent Platform LOOP

Protocol version: `1.3.1`。母檔只下指示；每輪只讀母檔加當前 step 的一個子檔。

## 執行指示（/goal 或 /loop 帶本檔）

1. 使用者 2026-12-24 定先做命令列、再做介面：CLI-01 到 UI-06 未完成前，順序以 PLAN.md「先做命令列、再做介面」的表為準，每步對應的票在該表。做完後，取計畫表最上面、依賴已完成、未 DONE 的 step，讀它的子檔。
2. 一輪一張子任務：先寫會失敗的測試，再實作，跑 `cargo xtask gate`。
3. 子任務 WAITING／BLOCKED 就記原因，換下一張，不停全案。
4. step 全過才標 DONE、寫 checkpoint、推版並同步現況圖與文件。

## 目標

- 企業可交付的 Agent：CLI → 公司 Gateway → 模型；桌面在 agent-ade repo；Windows、macOS、Linux 都必交。
- 可靠可量測：壞工具呼叫重送、有界重試、時間收尾、用量紀錄、外部驗證（借自 ple-harness）。
- 比賽版在 ple-harness repo 做，本案不做。不做完整 IDE、純 Web、模型格式轉換。

## 整體驗收

- [ ] A1 三平台 CLI 連真 Gateway 完成任務，成功只由驗證器判定
- [ ] A2 拒絕、取消、崩潰重開不重做副作用，取消後零寫入
- [ ] A3 知識檢索、記憶、電腦操作各過正反驗收
- [ ] A4 桌面讀同一事件契約並接續任務
- [ ] A5 企業門檻與整體評測全過，未跑項目明列
- [ ] A6 R01、V01 每項都有陰性對照
- [ ] A7 現況與目標的文件、架構圖、循序圖、類別圖一致

## 計畫（依執行順序；子檔在 agent-platform/）

| step | 大綱                       | 子檔                   | 依賴    | 狀態    |
| ---- | -------------------------- | ---------------------- | ------- | ------- |
| D00  | 修正現況與目標偏移、循序圖 | D00-drift.md           | 無      | DONE    |
| S00  | 品質底座                   | S00-quality.md         | 無      | DONE    |
| P01  | 核心迴圈與任務紀錄         | P01-core.md            | S00     | WAITING |
| R01  | 模型與工具可靠度           | R01-reliability.md     | P01     | PENDING |
| P02  | CLI 連真 Gateway           | P02-cli.md             | P01     | WAITING |
| V01  | 驗證能力與計畫接線         | V01-verification.md    | P02     | PENDING |
| E01  | 政策、隔離、稽核、秘密     | E01-enterprise.md      | P01     | PENDING |
| P03a | 三平台安裝（預覽）         | P03a-install.md        | P02     | WAITING |
| P04  | 接續、跨程序取消           | P04-resume.md          | P02     | DONE    |
| Q01  | 排程器、收件匣、任務庫 v5  | Q01-scheduler.md       | P04     | PENDING |
| P05a | 知識檢索常用格式           | P05a-knowledge.md      | P04     | PENDING |
| P03b | 完整安裝                   | P03b-install-full.md   | P05a    | PENDING |
| P05b | 知識檢索大檔               | P05b-knowledge-wide.md | P05a    | PENDING |
| P06  | 長期記憶                   | P06-memory.md          | P04     | PENDING |
| P07  | 電腦操作                   | P07-computer.md        | P04,E01 | PENDING |
| P09  | 桌面 ADE                   | P09-ade.md             | P04     | WAITING |
| P08  | 整體評測                   | P08-eval.md            | P02     | PENDING |
| P10  | 交接                       | P10-handoff.md         | 全部    | PENDING |

M00、PLE1 已 DONE。

## 交付點

內部：D00、S00、M00、P04、R01、V01、Q01、PLE1。階段交付：P02、P03b、P09、P10。部署前須過 P08 與企業門檻。

## 需要人或外部條件（不擋其他票）

真人驗收；Windows／macOS 實機；正式發布金鑰；簽章憑證（花錢）。

## 目前狀態

- 已有程式：M1–M3、M8；`scheduler` 未建。
- 未證明：Windows／macOS、公司 Gateway（非本機）、真人驗收（P02-C9、P03a-I4）、正式發布金鑰（P03a-I2）。
- CLI-01～13、UI-01～06：Linux 上能驗的都已合併，其餘等上面的外部條件
- 下一步：R01
- owner：單一寫入者
- checkpoint：agent-platform.checkpoints.jsonl（只經 ~/tools/cash-rule-checkpoint 寫）
