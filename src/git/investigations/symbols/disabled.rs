use super::Symbol;
pub(super) fn supported(_: &str) -> bool {
    false
}
pub(super) const SCRIPT: &str = "JavaScript/TypeScript";
pub(super) fn family(_: &str) -> Option<&'static str> {
    None
}
pub(super) fn language_name(_: &str) -> &'static str {
    ""
}
/// Without grammars nothing is found; `navigate::find` says so before it asks.
pub(super) mod names {
    use super::super::navigate::{Definition, Reference};
    #[derive(Debug, Default)]
    pub(in super::super) struct Found {
        pub definitions: Vec<Definition>,
        pub locals: Vec<Local>,
        pub uses: Vec<Used>,
        pub not_names: Vec<(usize, usize)>,
        pub in_text: Vec<usize>,
        pub unseen: usize,
        pub broken: bool,
    }
    #[derive(Debug)]
    pub(in super::super) struct Local {
        pub definition: Definition,
        pub function: String,
    }
    #[derive(Debug)]
    pub(in super::super) struct Used {
        pub reference: Reference,
        pub local: Option<usize>,
    }
    impl Local {
        pub fn in_text(&self, _: &[usize]) -> usize {
            0
        }
    }
    impl Found {
        pub fn local_at(&self, _: (usize, usize)) -> Option<usize> {
            None
        }
    }
    pub(in super::super) fn scan(_: &str, _: &str, _: &str, _: &dyn Fn() -> bool) -> Option<Found> {
        None
    }
}
pub(super) fn parse(
    _: &str,
    _: &str,
    _: &str,
    _: &dyn Fn() -> bool,
) -> Result<Vec<Symbol>, String> {
    Err(crate::i18n::text(
        "backend-this-build-has-symbol-history-disabled-enable-the-symbol-history-c9b07c",
    )
    .into())
}
