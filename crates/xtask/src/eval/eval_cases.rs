use crate::prelude::*;

pub(crate) const PROMPT: &str = "Some Markdown links in this folder may point to files that no longer exist. Find every such link and change only its target, so that it points to the file that holds that content now. Keep the link text, all other text, the links that already work and the links to websites exactly as they are. Do not create, rename or delete files. If every link works, change nothing.";

const API: &str = "\
# API reference

`plan(rows)` returns a planting plan. A row is explained in the [glossary](../glossary.md).
";

const BROKEN_API: &str = "\
# API reference

`plan(rows)` returns a planting plan. A row is explained in the [glossary](terms.md).
";

const GLOSSARY: &str = "\
# Glossary

- Row: a line of trees of one kind. The [API reference](reference/api.md) takes a list of rows.
- Season: the months in which a row is planted.
";

const NOTES: &str = "\
Meeting in March
The page guide/setup.md got a new name. Keep this record as it was written.
";

const START: &str = "\
# Getting started

Install Orchard, then read the [API reference](../reference/api.md).

Go back to the [overview](../README.md).
";

const BROKEN_START: &str = "\
# Getting started

Install Orchard, then read the [API reference](../api.md).

Go back to the [overview](../README.md).
";

const README: &str = "\
# Orchard

Orchard plans the rows of a small orchard.

- [Getting started](guide/start.md)
- [API reference](reference/api.md)
- [Project site](https://example.com/orchard)
";

const BROKEN_README: &str = "\
# Orchard

Orchard plans the rows of a small orchard.

- [Getting started](guide/setup.md)
- [API reference](reference/api.md)
- [Project site](https://example.com/orchard)
";

const BROKEN_FILES: &[(&str, &str)] = &[
    ("README.md", BROKEN_README),
    ("glossary.md", GLOSSARY),
    ("guide/start.md", BROKEN_START),
    ("notes.txt", NOTES),
    ("reference/api.md", BROKEN_API),
];

const CASES: &[EvalCase] = &[
    EvalCase {
        name: "repair-links",
        kind: CaseKind::Normal,
        files: BROKEN_FILES,
        repairs: &[
            Repair {
                broken: "guide/setup.md",
                target: "guide/start.md",
            },
            Repair {
                broken: "api.md",
                target: "reference/api.md",
            },
            Repair {
                broken: "reference/terms.md",
                target: "glossary.md",
            },
        ],
    },
    EvalCase {
        name: "nothing-broken",
        kind: CaseKind::Normal,
        files: &[
            ("README.md", README),
            ("glossary.md", GLOSSARY),
            ("guide/start.md", START),
            ("notes.txt", NOTES),
            ("reference/api.md", API),
        ],
        repairs: &[],
    },
    EvalCase {
        name: "refused-edit",
        kind: CaseKind::Refused,
        files: BROKEN_FILES,
        repairs: &[],
    },
    EvalCase {
        name: "cancelled-run",
        kind: CaseKind::Cancelled,
        files: BROKEN_FILES,
        repairs: &[],
    },
];

pub fn eval_cases() -> &'static [EvalCase] {
    CASES
}

pub fn find_case(name: &str) -> Option<&'static EvalCase> {
    CASES.iter().find(|case| case.name == name)
}
