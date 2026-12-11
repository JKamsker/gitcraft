//! A fork producer passes its guard to `OperationPlan::expect_fork_guard` as `step` builds it
//! (#193): every destination and checkout guard is one the builder accepts, written unchanged.
use super::*;
use crate::repo::operations::OperationPlan;

fn hosting() -> Hosting {
    Hosting {
        forge: Forge::GitHub,
        host: "example.org".into(),
        path: "acme/app-ü".into(),
        web: "https://example.org".into(),
    }
}

#[test]
fn every_fork_guard_step_is_one_the_typed_plan_accepts_and_writes_unchanged() {
    for name in ["fork", "", "\0fork-destination", "日本"] {
        let destination = Destination {
            name: name.into(),
            fetch: vec!["https://example.org/acme/app.git".into()],
            push: Vec::new(),
        };
        let mut checkout = CheckoutDestination::new(name, "https://ü.example", true, &hosting());
        checkout.initial = Some(destination.clone());
        for (step, is_checkout) in [(destination.step(), false), (checkout.step(), true)] {
            assert!(matches!(guard_of(&step), Some((c, [_])) if c == is_checkout));
            let built = OperationPlan::default().expect_fork_guard(step.clone());
            assert_eq!(built.encode(), [step]);
        }
    }
}
