# D00 修正現況與目標偏移

母檔：../agent-platform.loop.md。只動文件與圖。

## 子任務

| id  | 做什麼                                                                          | 驗收（含陰性對照）                        | 狀態    |
| --- | ------------------------------------------------------------------------------- | ----------------------------------------- | ------- |
| G1  | 母檔與子檔改成一次可跑的計畫                                                    | 母檔 ≤3000 字元；每個 step 有子檔         | DONE    |
| G2  | PLAN.md、mortal-agent.md 的比賽版內容改指向 ple-harness                         | 搜「比賽版」只剩指向或歷史決策            | PENDING |
| G3  | 過期敘述：mortal-agent.md「現況」仍寫 `Agent::run`；批准流程舊字                | 搜 `approval_mode`、`Agent::run` 只剩歷史 | PENDING |
| G4  | 目標架構圖、類別圖：移除人工批准與比賽框，加入 R01、V01；HTML 存 docs/diagrams/ | 逐頁目視、白底檢查                        | PENDING |
| G5  | 新增現況與目標循序圖（一次任務從 CLI 到驗證）                                   | 現況圖每步可指到程式；逐頁目視、白底      | PENDING |
| G6  | 現況架構圖、類別圖逐框對程式                                                    | 列出不符處並修；`cargo xtask gate` 通過   | PENDING |

## 完成條件

G1–G6 完成。圖風格依 mortal-agent-architecture.pdf，直線只連相鄰區塊。
