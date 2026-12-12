//! What `Plan::decode` reads each saved step back as, in words, for the tests of producers
//! outside this module: every step a producer saves must read back as the step it built (#193).
use super::*;

/// What each step of `ops` decodes as: `git`, `expect-ref <name> <tip>`,
/// `expect-symref <name> <target>`, `try <args>`, `tracking`, or the decoded step itself for
/// the other kinds.
pub(in crate::repo) fn read_back(ops: &[Vec<String>]) -> Vec<String> {
    Plan::decode(ops)
        .steps()
        .map(|step| match step.kind {
            Step::Git => "git".to_owned(),
            Step::Expectation(Precondition::Ref { name, tip }) => {
                format!("expect-ref {name} {tip}")
            }
            Step::Expectation(Precondition::Symref {
                name,
                target,
                directory: None,
            }) => format!("expect-symref {name} {target}"),
            Step::Try { args, .. } => format!("try {}", args.join(" ")),
            Step::TrackingApply { .. } => "tracking".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}
