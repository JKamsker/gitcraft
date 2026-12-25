use super::*;

pub(super) const ROWS: &[(usize, Case)] = &[
    (
        88,
        Case {
            raw: "Tests are running already: stop them first",
            id: "repo-workflows-test_lane-start-tests-aa89f17f",
            args: &[],
        },
    ),
    (
        144,
        Case {
            raw: "Type the command to test with",
            id: "repo-workflows-test_lane-start-tests-4b88f5c5",
            args: &[],
        },
    ),
    (
        332,
        Case {
            raw: "Take 1234 generated files into the index",
            id: "generators-operation-stage",
            args: &[("count", Sample::Number(1234))],
        },
    ),
];
