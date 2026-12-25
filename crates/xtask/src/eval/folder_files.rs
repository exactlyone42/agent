use crate::prelude::*;

pub(crate) type FolderFiles = BTreeMap<String, Vec<u8>>;

pub(crate) fn case_files(case: &EvalCase) -> FolderFiles {
    let parents = case
        .files
        .iter()
        .filter_map(|(name, _)| name.rsplit_once(GIT_PATH_SEPARATOR))
        .map(|(parent, _)| (folder_name(parent), Vec::new()));
    let files = case
        .files
        .iter()
        .map(|(name, content)| ((*name).to_owned(), content.as_bytes().to_vec()));
    parents.chain(files).collect()
}

pub(crate) fn folder_files(root: &Path) -> Result<FolderFiles, XtaskError> {
    let mut found = FolderFiles::new();
    collect("", root, &mut found)?;
    Ok(found)
}

fn collect(prefix: &str, folder: &Path, found: &mut FolderFiles) -> Result<(), XtaskError> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        insert(name, &entry.path(), found)?;
    }
    Ok(())
}

fn insert(name: String, path: &Path, found: &mut FolderFiles) -> Result<(), XtaskError> {
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_dir() {
        let name = folder_name(&name);
        found.insert(name.clone(), Vec::new());
        return collect(&name, path, found);
    }
    if kind.is_symlink() {
        found.insert(name, text(&fs::read_link(path)?).into_bytes());
        return Ok(());
    }
    found.insert(name, fs::read(path)?);
    Ok(())
}

fn folder_name(name: &str) -> String {
    format!("{name}{GIT_PATH_SEPARATOR}")
}
