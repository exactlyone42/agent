pub const FILE_LIMIT: u64 = 1024 * 1024;
pub const READ_INPUT_TOOL: &str = "read_input";
pub const WRITE_OUTPUT_TOOL: &str = "write_output";
pub const READ_INPUT_DESCRIPTION: &str = "Read the source file that the user named and authorized; a long file comes in parts, and offset is the byte where the next part starts";
pub const WRITE_OUTPUT_DESCRIPTION: &str = "Create the new artifact file that the user named and authorized; never overwrite existing data";
pub const WRITE_OUTPUT_DONE: &str =
    "the artifact was written and still needs independent verification";

pub(crate) const LIST_FILES_TOOL: &str = "list_files";
pub(crate) const READ_FILE_TOOL: &str = "read_file";
pub(crate) const EDIT_FILE_TOOL: &str = "edit_file";
pub(crate) const FOLDER_TOOLS: [&str; 3] = [LIST_FILES_TOOL, READ_FILE_TOOL, EDIT_FILE_TOOL];

pub(crate) const LIST_FILES_DESCRIPTION: &str = "List one level of a folder; path is . for the task folder itself, or a folder inside it; a name that ends with / is a folder, and links are counted but not listed";
pub(crate) const READ_FILE_DESCRIPTION: &str = "Read a text file in the task folder; a long file comes in parts, and offset is the byte where the next part starts";
pub(crate) const EDIT_FILE_DESCRIPTION: &str = "Replace old_text with new_text in a text file in the task folder; read the file first, and copy old_text exactly so that it is found in one place only";

pub(crate) const EDIT_FILE_DONE: &str =
    "the file was changed and still needs independent verification";
pub(crate) const EDIT_FILE_NOT_DURABLE: &str = "the file was changed, but the folder could not be saved to the disk, so the change may be lost if the power fails";
