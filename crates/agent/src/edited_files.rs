use crate::file_check::input::read_text;
use crate::folder_file::{FolderFile, open_folder};
use crate::line_diff::line_diff;
use crate::prelude::*;
use crate::store::{file_changes::FileEdit, sqlite_settings::RUN_RECORDS_SCHEMA_VERSION};
use crate::task_result::{Change, FileResult};
use cap_std::fs::Dir;

struct EditedFile {
    path: String,
    before_hash: String,
    after_hash: String,
    edits: Vec<FileEdit>,
}

impl TaskStore {
    pub(crate) fn edited_files(&self, task_id: &str) -> Result<Vec<FileResult>, StoreError> {
        if self.schema_version < RUN_RECORDS_SCHEMA_VERSION {
            return Ok(Vec::new());
        }
        let edits = self.file_edits(task_id)?;
        let unconfirmed = self.unconfirmed_edits(task_id)?;
        if edits.is_empty() && unconfirmed.is_empty() {
            return Ok(Vec::new());
        }
        let folder_path = self
            .spec(task_id)?
            .task
            .folder
            .ok_or(StoreError::InvalidSpec)?;
        let folder = open_folder(&folder_path).ok();
        let on_disk = |path: &str| {
            let relative = Path::new(path).strip_prefix(&folder_path).ok()?;
            current_hash(folder.as_ref()?, relative)
        };
        let mut files: Vec<_> = join_edits(edits)
            .into_iter()
            .map(|file| {
                let changed = on_disk(&file.path).as_ref() != Some(&file.after_hash);
                self.edited_file(file, changed)
            })
            .collect();
        let unconfirmed = unconfirmed
            .into_iter()
            .filter(|edit| on_disk(&edit.path).as_ref() != Some(&edit.before_hash))
            .map(|edit| FileResult {
                original_path: self.original(&edit.before_hash).map(|(path, _)| path),
                path: edit.path,
                change: Change::Unconfirmed,
                diff: None,
                changed_after_task: None,
            });
        files.extend(unconfirmed);
        Ok(files)
    }

    fn edited_file(&self, file: EditedFile, changed_after_task: bool) -> FileResult {
        let (original_path, diff) = self
            .original(&file.before_hash)
            .and_then(|(path, content)| Some((path, file.diff(&content)?)))
            .unzip();
        FileResult {
            path: file.path,
            change: Change::Edited,
            original_path,
            diff,
            changed_after_task: Some(changed_after_task),
        }
    }

    fn original(&self, content_hash: &str) -> Option<(String, String)> {
        let path = self.original_file(content_hash)?;
        let content = read_text(&path)?;
        let path = path.into_os_string().into_string().ok()?;
        (digest(&content) == content_hash).then_some((path, content))
    }
}

impl EditedFile {
    fn diff(&self, original: &str) -> Option<String> {
        let edited = self
            .edits
            .iter()
            .try_fold(original.to_owned(), |content, edit| {
                edit.args.apply(&content)
            })?;
        Some(line_diff(original, &edited))
    }
}

fn join_edits(edits: Vec<FileEdit>) -> Vec<EditedFile> {
    let mut files: Vec<EditedFile> = Vec::new();
    for edit in edits {
        let earlier = files.iter_mut().rfind(|file| file.path == edit.path);
        match earlier {
            Some(file) if file.after_hash == edit.before_hash => {
                file.after_hash.clone_from(&edit.after_hash);
                file.edits.push(edit);
            }
            _ => files.push(EditedFile {
                path: edit.path.clone(),
                before_hash: edit.before_hash.clone(),
                after_hash: edit.after_hash.clone(),
                edits: vec![edit],
            }),
        }
    }
    files
}

fn current_hash(folder: &Dir, path: &Path) -> Option<String> {
    let file = FolderFile::open(folder, path).ok()?;
    Some(digest(&file.content))
}
