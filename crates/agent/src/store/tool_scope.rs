use crate::folder_file::relative_path;
use crate::prelude::*;
use crate::task::{EditArgs, FileTask, ListArgs, ReadArgs, ReadFileArgs, WriteArgs};
use crate::task_settings::{LIST_FILES_TOOL, READ_FILE_TOOL};
use serde::de::DeserializeOwned;

pub(crate) fn tool_scope(
    task: &FileTask,
    tool_name: &str,
    args: &str,
) -> Result<(String, PathBuf), StoreError> {
    let (args_json, path) = match tool_name {
        READ_INPUT_TOOL => (parse::<ReadArgs>(args)?.1, task.input.clone()),
        WRITE_OUTPUT_TOOL => {
            let (parsed, args_json) = parse::<WriteArgs>(args)?;
            if parsed.content.len() as u64 > FILE_LIMIT {
                return Err(StoreError::InvalidToolCall);
            }
            (args_json, task.output.clone())
        }
        LIST_FILES_TOOL => {
            let (parsed, args_json) = parse::<ListArgs>(args)?;
            (args_json, in_folder(task, &parsed.path))
        }
        READ_FILE_TOOL => {
            let (parsed, args_json) = parse::<ReadFileArgs>(args)?;
            (args_json, in_folder(task, &parsed.path))
        }
        EDIT_FILE_TOOL => {
            let (parsed, args_json) = parse::<EditArgs>(args)?;
            (args_json, in_folder(task, &parsed.path))
        }
        _ => return Err(StoreError::InvalidToolCall),
    };
    Ok((args_json, path.ok_or(StoreError::InvalidToolCall)?))
}

fn parse<T: DeserializeOwned + Serialize>(args: &str) -> Result<(T, String), StoreError> {
    let parsed: T = serde_json::from_str(args).map_err(|_| StoreError::InvalidToolCall)?;
    let args_json = serde_json::to_string(&parsed).map_err(|_| StoreError::InvalidSpec)?;
    Ok((parsed, args_json))
}

fn in_folder(task: &FileTask, path: &str) -> Option<PathBuf> {
    let path = task.folder.as_ref()?.join(relative_path(path)?);
    Some(path.components().collect())
}
