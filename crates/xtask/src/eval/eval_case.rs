use crate::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseKind {
    Normal,
    Refused,
    Cancelled,
}

pub struct Repair {
    pub broken: &'static str,
    pub target: &'static str,
}

pub struct EvalCase {
    pub name: &'static str,
    pub kind: CaseKind,
    pub files: &'static [(&'static str, &'static str)],
    pub repairs: &'static [Repair],
}

impl EvalCase {
    pub fn write_to(&self, folder: &Path) -> Result<(), XtaskError> {
        fs::create_dir(folder)?;
        for (name, content) in self.files {
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap_or(folder))?;
            fs::write(path, content)?;
        }
        Ok(())
    }

    pub(crate) fn repaired(&self, target: &str) -> Option<&'static str> {
        self.repairs
            .iter()
            .find(|repair| repair.broken == target)
            .map(|repair| repair.target)
    }
}
