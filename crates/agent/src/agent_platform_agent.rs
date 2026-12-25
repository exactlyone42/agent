#[cfg(not(any(unix, windows)))]
compile_error!("agent-platform-agent supports only unix and windows");

mod edit_file;
mod edited_files;
mod file_access;
#[path = "task.rs"]
mod file_task;
mod folder_file;
mod interrupted_task;
mod line_diff;
mod list_files;
mod prelude;
mod read_file;
mod read_input;
mod task_folder;
mod task_journal;
mod task_limits;
pub mod task_result;
mod task_settings;
mod text_page;
mod tool_args;
pub mod tool_refusal;
mod tool_refusal_messages;
mod write_output;

pub use interrupted_task::InterruptedTask;
pub use task_folder::TaskFolder;
pub use task_journal::TaskJournal;

pub mod task_approval {
    pub(crate) mod fault_of;
    pub(crate) mod gate;
    pub(crate) mod task_approvals;

    pub use gate::{TaskGate, task_gate};
    pub use task_approvals::TaskApprovals;
}

mod file_check {
    pub mod input;
    pub mod verification;

    pub mod single_link {
        #[cfg_attr(unix, path = "unix.rs")]
        #[cfg_attr(windows, path = "windows.rs")]
        mod sys;

        pub use sys::single_link;
    }
}

mod runtime {
    pub mod agent_runtime;
    pub mod arbitration;
    mod model_calls;
    pub mod pending_tools;
    mod run_scope;
    mod run_state;
    mod time_budget;
}

pub mod store {
    pub(crate) mod append;
    pub(crate) mod approval_limits;
    pub(crate) mod approval_status;
    pub(crate) mod approvals;
    pub(crate) mod backup;
    pub(crate) mod close_intents;
    pub(crate) mod conversation;
    pub(crate) mod digest;
    pub(crate) mod event_kind;
    pub(crate) mod file_changes;
    pub(crate) mod file_reads;
    pub(crate) mod instructions;
    pub(crate) mod intent_status;
    pub(crate) mod migrate;
    pub(crate) mod model_calls;
    pub(crate) mod open_connection;
    mod run_slot;
    pub(crate) mod sqlite_settings;
    pub(crate) mod store_error;
    pub(crate) mod stored_versions;
    pub(crate) mod take_over;
    pub(crate) mod task_events;
    pub(crate) mod task_list;
    pub(crate) mod task_lock;
    pub(crate) mod task_requests;
    pub(crate) mod task_state;
    pub(crate) mod task_store;
    pub(crate) mod tool_scope;
    pub(crate) mod written_file;

    pub use approval_limits::{APPROVAL_TTL_SECONDS, TOOL_CALL_LIMIT};
    pub use approval_status::ApprovalStatus;
    pub use approvals::{Claim, PreparedIntent, TaskSpec};
    pub use backup::BackupError;
    pub use event_kind::EVENT_TYPES;
    pub use model_calls::ModelCallRecord;
    pub use sqlite_settings::{EVENT_PAGE_SIZE, TASK_PAGE_SIZE};
    pub use store_error::StoreError;
    pub use task_events::TaskEvent;
    pub use task_list::TaskSummary;
    pub use task_state::{INTERRUPTED, TaskState};
    pub use task_store::{StoreAccess, TaskRecord, TaskStore};
}

pub mod task {
    pub use crate::file_task::{
        ArtifactState, FileTask, Progress, TaskError, TaskReport, run_file_task,
    };
    pub use crate::task_limits::TaskLimits;
    pub use crate::task_settings::{
        FILE_LIMIT, READ_INPUT_DESCRIPTION, READ_INPUT_TOOL, WRITE_OUTPUT_DESCRIPTION,
        WRITE_OUTPUT_DONE, WRITE_OUTPUT_TOOL,
    };
    pub(crate) use crate::tool_args::{EditArgs, ListArgs, ReadArgs, ReadFileArgs, WriteArgs};
    pub use agent_harness::CancellationToken;
}

pub use file_check::{input, single_link, verification};
pub use runtime::{agent_runtime, arbitration, pending_tools};
