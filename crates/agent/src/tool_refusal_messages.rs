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
