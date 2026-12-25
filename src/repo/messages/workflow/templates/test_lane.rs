pub(super) const ROWS: &[(usize, crate::repo::messages::TemplateSpec)] = &[
    (
        88,
        (
            "(?s)^Tests are running already: stop them first$",
            "repo-workflows-test_lane-start-tests-aa89f17f",
            &[],
        ),
    ),
    (
        144,
        (
            "(?s)^Type the command to test with$",
            "repo-workflows-test_lane-start-tests-4b88f5c5",
            &[],
        ),
    ),
    (
        332,
        (
            "(?s)^Take ([0-9]+) generated file(?:s?) into the index$",
            "generators-operation-stage",
            &[("count", true)],
        ),
    ),
];
