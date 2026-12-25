pub(crate) const READ_CANCELLED: &str = "the task was asked to stop, so reading is cancelled";
pub(crate) const SOURCE_STATE: &str = "the source state is invalid";
pub(crate) const READ_NOT_AUTHORIZED: &str = "the user did not authorize reading the source";
pub(crate) const SOURCE_TOO_LARGE: &str = "the source exceeds the size limit";
pub(crate) const OFFSET_OUTSIDE: &str =
    "the offset is past the end of the text or inside a character";
pub(crate) const INVALID_ARGUMENTS: &str = "the arguments do not match the schema";
pub(crate) const WRITE_CANCELLED: &str = "the task was asked to stop, so writing is cancelled";
pub(crate) const WRITE_NOT_AUTHORIZED: &str = "the user did not authorize writing the artifact";
pub(crate) const ARTIFACT_TOO_LARGE: &str = "the artifact exceeds the size limit";
pub(crate) const ARTIFACT_STATE: &str = "the artifact state is invalid";
pub(crate) const ARTIFACT_EXISTS: &str =
    "the artifact was already written and is not written again";

pub(crate) const FOLDER_UNAVAILABLE: &str =
    "the path must name a folder in the task folder; links are not followed";
pub(crate) const FILE_UNAVAILABLE: &str =
    "the path must name a regular file in the task folder; links are not followed";
pub(crate) const FILE_TOO_LARGE: &str = "the file exceeds the size limit";
pub(crate) const FILE_NOT_TEXT: &str = "the file is not UTF-8 text";
pub(crate) const FILE_NOT_READ: &str = "use read_file before you change this file";
pub(crate) const FILE_CHANGED: &str = "the file changed after you read it; read it again";
pub(crate) const TEXT_NOT_UNIQUE: &str = "old_text must be found in exactly one place in the file";
pub(crate) const FILE_READ_ONLY: &str = "the file is read-only, so it was not changed";
pub(crate) const FILE_NOT_SAVED: &str = "the file was not changed, because saving failed";
