mod accept_loop;
mod assert_contract;
mod assert_secret_absent;
mod await_flag;
mod cancel_task;
mod case;
mod closed_output;
mod collect_lines;
mod command_arguments;
mod compile_fixture;
mod completion;
mod contract_v1;
mod count_events;
mod doctor;
mod english_messages;
mod error_codes;
mod existing_directory_without_database;
mod fake_server;
mod file_task_handler;
mod file_task_run;
mod file_tasks;
mod folder_results;
mod folder_rules;
mod folder_task;
mod folder_tools;
mod follow_events;
mod gateway_hosts;
mod held_task;
mod instruct_task;
mod invalid_configuration;
mod invalid_state_directory;
mod locale_selection;
mod model_calls;
mod model_failures;
mod open_database;
mod outcome;
mod output_call;
mod output_only_task;
mod planned_call;
mod queries_refuse_missing;
mod read_request;
mod removed_approval;
mod run_each;
mod running;
mod serve_connection;
mod stored_result;
mod task_id_of;
mod task_limits;
mod task_results;
mod task_slots;
mod text_message;
mod text_tool_calls;
mod tool_call_message;
mod url_policy;
mod usage_with;
mod write_json;
mod write_redirect;
mod write_reply;

#[cfg(target_os = "linux")]
mod cancel_around_write;
#[cfg(target_os = "linux")]
mod crash_task;
#[cfg(unix)]
mod empty_store;
#[cfg(unix)]
mod fifo_source;
#[cfg(target_os = "linux")]
mod folder_access;
#[cfg(target_os = "linux")]
mod folder_faults;
#[cfg(unix)]
mod folder_links;
#[cfg(target_os = "linux")]
mod full_output;
#[cfg(unix)]
mod hold_until_disconnect;
#[cfg(unix)]
mod interrupt_pending_model;
#[cfg(unix)]
mod invalid_key_encoding;
#[cfg(unix)]
mod keep_open;
#[cfg(target_os = "linux")]
mod list_tasks;
#[cfg(unix)]
mod make_fifo;
#[cfg(target_os = "linux")]
mod old_store;
#[cfg(unix)]
mod record_scenario;
#[cfg(target_os = "linux")]
mod resume_after_kill;
#[cfg(unix)]
mod resume_task;
#[cfg(target_os = "linux")]
mod second_interrupt;
#[cfg(target_os = "linux")]
mod set_access_rules;
#[cfg(unix)]
mod set_mode;
#[cfg(target_os = "linux")]
mod source_replaced;
#[cfg(unix)]
mod state_links_rejected;
#[cfg(target_os = "linux")]
mod stop_around_write;
#[cfg(target_os = "linux")]
mod store_upgrade;
#[cfg(unix)]
mod sync_pipes;
#[cfg(unix)]
mod tool_records;
#[cfg(unix)]
mod unreadable_database_path;
#[cfg(target_os = "linux")]
mod write_once;
