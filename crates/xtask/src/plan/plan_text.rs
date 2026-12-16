pub(crate) const PAGE_SUBTITLE: &str =
    "Agent Platform｜現行計畫圖文版｜三平台均為必要交付；所有產品驗收待執行。";
pub(crate) const PAGE_FOOTER: &str = "｜實線箭頭：標示的步驟、控制或資料傳遞；雙箭頭：請求／回應；虛線框：部署或責任群組。本文不是測試通過報告。";
pub(crate) const CONTRACT_START: &str = "## 部件責任與替換驗收";
pub(crate) const CONTRACT_END: &str = "## 整體完整性檢查";
pub(crate) const CONTRACT_TITLE_PREFIX: &str = "部件契約 ";
pub(crate) const CONTRACT_TITLE_SUFFIX: &str = "｜責任、替換與故障驗收";
pub(crate) const CONTRACT_NOTE: &str = "每個部件另須有：輸入輸出版本、權限、資料擁有者、錯誤與取消、重試／副作用、資源、觀測、遷移／回退、上下游整合。相關驗收卡見前頁需求群對照。";
pub(crate) const CASE_SEPARATOR: char = '｜';
pub(crate) const FIELD_SEPARATOR: char = '：';
pub(crate) const STAGE_FIELD: &str = "階段";
pub(crate) const CARD_FIELDS: [&str; 6] = ["前置", "操作", "通過", "失敗對照", "證據", "AI／真人"];
pub(crate) const CASE_TITLE_PREFIX: &str = "驗收操作卡｜";
pub(crate) const CASE_NOTE: &str = "共用案例每個必交 OS／CPU 與適用入口分別執行。具名執行者／真人驗收者在實跑前填入；不得以角色名稱或 AI 模擬簽收。安全與假成功反例未過就不能放行。";
pub(crate) const FAULT_START: &str = "## 故障清單與可觀測的結果";
pub(crate) const FAULT_END: &str = "## 報表與回歸";
pub(crate) const FAULT_TITLE: &str = "故障注入覆蓋｜正常、故障、失敗對照都要有";
