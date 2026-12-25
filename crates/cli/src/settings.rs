use std::time::Duration;

pub const STATE_DIR_ENV: &str = "AGENT_STATE_DIR";
pub const API_KEY_ENV: &str = "AGENT_API_KEY";
pub const LANGUAGE_ENV: &str = "AGENT_LANG";
pub const LANGUAGE_ENV_PRIORITY: [&str; 4] = [LANGUAGE_ENV, "LC_ALL", "LC_MESSAGES", "LANG"];
pub const TRADITIONAL_CHINESE_TAGS: [&str; 4] = ["zh-tw", "zh-hant", "zh-hk", "zh-mo"];
pub const APP_NAME: &str = "agent-platform";
pub const DATABASE_FILE: &str = "tasks.sqlite3";
pub const SETTINGS_FILE: &str = "settings.json";
pub const CONTRACT_VERSION: &str = "1.9";
pub const COMMAND_HELP: &str = "--help";
pub const COMMAND_VERSION: &str = "version";
pub const COMMAND_STATUS: &str = "status";
pub const COMMAND_EVENTS: &str = "events";
pub const COMMAND_RUN: &str = "run";
pub const COMMAND_LIST: &str = "list";
pub const COMMAND_RESULT: &str = "result";
pub const COMMAND_CANCEL: &str = "cancel";
pub const COMMAND_RESUME: &str = "resume";
pub const COMMAND_INSTRUCT: &str = "instruct";
pub const COMMAND_DOCTOR: &str = "doctor";
pub const OPTION_FOLLOW: &str = "--follow";
pub const COMMANDS: [&str; 11] = [
    COMMAND_HELP,
    COMMAND_VERSION,
    COMMAND_RUN,
    COMMAND_STATUS,
    COMMAND_EVENTS,
    COMMAND_LIST,
    COMMAND_RESULT,
    COMMAND_CANCEL,
    COMMAND_RESUME,
    COMMAND_INSTRUCT,
    COMMAND_DOCTOR,
];
pub const SCHEME_HTTP: &str = "http";
pub const SCHEME_HTTPS: &str = "https";
pub const BYTES_PER_KIB: u64 = 1024;
pub const TASK_FILE_LIMIT_KIB: u64 = 64;
pub const TASK_FILE_LIMIT: u64 = TASK_FILE_LIMIT_KIB * BYTES_PER_KIB;
pub const SETTINGS_FILE_LIMIT: u64 = 64 * BYTES_PER_KIB;
pub const MODEL_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
pub const SERVICE_CHECK_TIMEOUT: Duration = Duration::from_secs(10);
pub const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(200);
pub const CANCEL_CHECK_INTERVAL: Duration = Duration::from_millis(500);
pub const CANCEL_WAIT: Duration = Duration::from_secs(10);
pub const INTERRUPTED_EXIT_CODE: u8 = 130;
pub const REVIEW_NEEDED_EXIT_CODE: u8 = 2;
