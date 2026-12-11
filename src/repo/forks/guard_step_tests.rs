//! The typed fork guards (`OperationPlan::expect_fork_destination` and `expect_fork_checkout`)
//! write exactly the steps `Destination::step` and `CheckoutDestination::step` write (#193).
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
fn a_typed_fork_destination_guard_writes_the_destinations_step() {
    for name in ["fork", "", "\0fork-destination", "日本"] {
        let destination = Destination {
            name: name.into(),
            fetch: vec!["https://example.org/acme/app.git".into()],
            push: Vec::new(),
        };
        let built = OperationPlan::default().expect_fork_destination(&destination.json());
        assert_eq!(built.encode(), [destination.step()]);
    }
}

#[test]
fn a_typed_fork_checkout_guard_writes_the_checkouts_step() {
    for (name, new) in [("fork", true), ("", false), ("\0fork-checkout", true)] {
        let mut checkout = CheckoutDestination::new(name, "https://ü.example", new, &hosting());
        checkout.initial = Some(Destination {
            name: name.into(),
            fetch: Vec::new(),
            push: vec!["ssh://example.org/acme".into()],
        });
        let built = OperationPlan::default().expect_fork_checkout(&checkout.json());
        assert_eq!(built.encode(), [checkout.step()]);
    }
}
