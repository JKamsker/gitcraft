//! Which templates a label may have been written with. There are over five hundred, and the
//! palette translates hundreds of labels at once: a pattern is tried (and compiled) only when
//! the label has the template's fixed words in it.
use super::{PaintFamily, TemplateSpec};
use std::sync::OnceLock;

pub(super) struct Template {
    pub(super) id: &'static str,
    pub(super) args: &'static [(&'static str, bool)],
    pattern: &'static str,
    compiled: OnceLock<regex::Regex>,
    /// What the pattern has before, between and after its groups. `None` for a pattern with
    /// more to it than groups and plain text, which is always tried.
    fixed: Option<Vec<String>>,
}

impl Template {
    fn new((pattern, id, args): TemplateSpec) -> Self {
        Self {
            id,
            args,
            pattern,
            compiled: OnceLock::new(),
            fixed: fixed_parts(pattern),
        }
    }

    pub(super) fn captures<'t>(&self, label: &'t str) -> Option<regex::Captures<'t>> {
        if !self.may_match(label) {
            return None;
        }
        self.regex().captures(label)
    }

    fn regex(&self) -> &regex::Regex {
        self.compiled.get_or_init(|| {
            // Invalid source-owned patterns are bugs, never an opaque-diagnostic fallback.
            // A test compiles every one.
            #[expect(
                clippy::expect_used,
                reason = "fixed source-owned regexes must fail loudly if malformed"
            )]
            regex::Regex::new(self.pattern).expect("fixed operation label pattern")
        })
    }

    /// Whether `label` has the fixed parts, in their order.
    fn may_match(&self, label: &str) -> bool {
        let Some([first, rest @ ..]) = self.fixed.as_deref() else {
            return true;
        };
        let Some((last, middle)) = rest.split_last() else {
            return label == first;
        };
        let Some(mut left) = label
            .strip_prefix(first.as_str())
            .and_then(|left| left.strip_suffix(last.as_str()))
        else {
            return false;
        };
        for part in middle {
            let Some(at) = left.find(part.as_str()) else {
                return false;
            };
            left = &left[at + part.len()..];
        }
        true
    }

    fn belongs_to(&self, family: PaintFamily) -> bool {
        let own = if self.id.starts_with("repo-workflows-review-") {
            PaintFamily::Review
        } else if self.id.starts_with("repo-workflows-") {
            PaintFamily::Workflow
        } else {
            PaintFamily::Legacy
        };
        match family {
            PaintFamily::WorkflowFixed => own == PaintFamily::Workflow && self.args.is_empty(),
            PaintFamily::CoreLines => self.id == "repo-core-0164",
            family => family == own,
        }
    }

    /// Whether a label beginning with `byte` may be written with it.
    fn may_begin_with(&self, byte: u8) -> bool {
        let first = self.fixed.as_ref().and_then(|fixed| fixed.first());
        first
            .and_then(|first| first.bytes().next())
            .is_none_or(|first| first == byte)
    }
}

/// A pattern's text around its groups: one part more than it has groups, some of them empty.
fn fixed_parts(pattern: &str) -> Option<Vec<String>> {
    let mut rest = pattern.strip_prefix("(?s)^")?.strip_suffix('$')?.chars();
    let mut parts = vec![String::new()];
    while let Some(c) = rest.next() {
        match c {
            '(' => {
                skip_group(&mut rest)?;
                parts.push(String::new());
            }
            '\\' => parts.last_mut()?.push(escaped(rest.next()?)?),
            '.' | '*' | '+' | '?' | '[' | ']' | '{' | '}' | '|' | ')' | '^' | '$' => return None,
            c => parts.last_mut()?.push(c),
        }
    }
    Some(parts)
}

/// Goes past the `)` of a group that has no group in it.
fn skip_group(rest: &mut std::str::Chars<'_>) -> Option<()> {
    loop {
        match rest.next()? {
            ')' => return Some(()),
            '(' | '\\' => return None,
            '[' if rest.find(|c| *c == ']').is_none() => return None,
            _ => {}
        }
    }
}

/// An escaped sign stands for itself; an escaped letter or digit has a meaning of its own.
fn escaped(c: char) -> Option<char> {
    (!c.is_alphanumeric()).then_some(c)
}

/// The templates in the order they are tried, found by family and by a label's first byte.
pub(super) struct Index {
    templates: Vec<Template>,
    lists: Vec<Vec<usize>>,
}

const FAMILIES: [PaintFamily; 5] = [
    PaintFamily::CoreLines,
    PaintFamily::WorkflowFixed,
    PaintFamily::Review,
    PaintFamily::Workflow,
    PaintFamily::Legacy,
];

impl Index {
    pub(super) fn new(specs: impl Iterator<Item = TemplateSpec>) -> Self {
        let templates: Vec<Template> = specs.map(Template::new).collect();
        let mut lists = Vec::with_capacity(FAMILIES.len() * 256);
        for family in FAMILIES {
            let own: Vec<usize> = (0..templates.len())
                .filter(|i| templates[*i].belongs_to(family))
                .collect();
            for byte in 0..=u8::MAX {
                let may = |i: &usize| templates[*i].may_begin_with(byte);
                lists.push(own.iter().copied().filter(may).collect());
            }
        }
        Self { templates, lists }
    }

    pub(super) fn candidates(
        &self,
        family: PaintFamily,
        label: &str,
    ) -> impl Iterator<Item = &Template> {
        // No fixed text begins with a zero: those of an empty label begin with a group.
        let byte = usize::from(label.bytes().next().unwrap_or(0));
        FAMILIES
            .iter()
            .position(|f| *f == family)
            .and_then(|at| self.lists.get(at * 256 + byte))
            .into_iter()
            .flatten()
            .map(|i| &self.templates[*i])
    }
}

#[cfg(test)]
mod tests {
    use super::super::templates;
    use super::*;

    #[test]
    fn fixed_parts_are_the_text_around_the_groups() {
        let parts = |pattern| fixed_parts(pattern).map(|parts| parts.join("|"));
        for (pattern, expected) in [
            ("(?s)^Go\\ offline$", Some("Go offline")),
            ("(?s)^Stage\\ (.*?)$", Some("Stage |")),
            ("(?s)^(.*?)\\ for\\ (.*?)$", Some("| for |")),
            ("(?s)^(A|B)\\ ([0-9]+)\\ line(.*?)!$", Some("| | line|!")),
            ("(?s)^colou?r$", None),
            ("(?s)^a|b$", None),
            ("(?s)^\\d$", None),
            ("(?s)^((a)b)$", None),
            ("^a$", None),
        ] {
            assert_eq!(parts(pattern).as_deref(), expected, "{pattern}");
        }
    }

    /// A label written with `template`, each of its groups given what fits it: the first of
    /// some choices, the digits of a hash, or `other`.
    fn written_with(template: &Template, other: &str) -> String {
        let mut label = String::new();
        let mut rest = template
            .pattern
            .trim_start_matches("(?s)^")
            .trim_end_matches('$')
            .chars();
        while let Some(c) = rest.next() {
            match c {
                '\\' => label.extend(rest.next()),
                '(' => {
                    let group: String = rest.by_ref().take_while(|c| *c != ')').collect();
                    match group.split_once('|') {
                        Some((first, _)) if first.ends_with("{40}") => {
                            label.push_str(&"a1".repeat(20))
                        }
                        Some((first, _)) => label.push_str(first),
                        None if group == "?:s?" => {}
                        None => label.push_str(other),
                    }
                }
                c => label.push(c),
            }
        }
        label
    }

    /// Every pattern compiles, and a label one matches is never kept from it.
    #[test]
    fn a_label_is_kept_only_from_patterns_that_do_not_match_it() {
        let index = templates();
        let labels: Vec<String> = index
            .templates
            .iter()
            .flat_map(|template| {
                let own = written_with(template, "3");
                let pattern = template.pattern;
                assert!(template.fixed.is_some(), "always tried: {pattern}");
                assert!(template.captures(&own).is_some(), "{own:?}: {pattern}");
                [
                    own,
                    written_with(template, ""),
                    written_with(template, " for Stage "),
                ]
            })
            .collect();
        for (n, template) in index.templates.iter().enumerate() {
            // Each label with a part of the patterns, its own always among them.
            let some = labels
                .iter()
                .enumerate()
                .filter(|(i, _)| i / 3 == n || (i + n) % 16 == 0);
            for (_, label) in some {
                if template.regex().is_match(label) {
                    assert!(template.may_match(label), "{label:?}: {}", template.pattern);
                    let byte = label.bytes().next().unwrap_or(0);
                    assert!(
                        template.may_begin_with(byte),
                        "{label:?}: {}",
                        template.pattern
                    );
                }
            }
        }
    }

    #[test]
    fn candidates_keep_their_order() {
        let index = templates();
        for family in FAMILIES {
            for byte in [b'P', b'(', 0] {
                let label = char::from(byte).to_string();
                let found: Vec<_> = index.candidates(family, &label).map(|t| t.id).collect();
                let expected: Vec<_> = index
                    .templates
                    .iter()
                    .filter(|t| t.belongs_to(family) && t.may_begin_with(byte))
                    .map(|t| t.id)
                    .collect();
                assert_eq!(found, expected);
            }
        }
    }
}
