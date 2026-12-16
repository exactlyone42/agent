use crate::prelude::*;

pub(crate) struct Card<'a> {
    pub(crate) ident: &'a str,
    pub(crate) title: &'a str,
    pub(crate) fields: BTreeMap<&'a str, &'a str>,
}
