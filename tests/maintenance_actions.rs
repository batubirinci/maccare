#[path = "../src/tauri_commands/maintenance_plan.rs"]
mod maintenance_plan;
use maintenance_plan::{Action, GateError, run_fixed};
#[test]
fn only_the_documented_unprivileged_job_has_a_fixed_command() {
    assert_eq!(
        Action::parse("quick-look").unwrap().command(),
        Some(("/usr/bin/qlmanage", &["-r"][..]))
    );
    for code in ["dns", "snapshots"] {
        let action = Action::parse(code).unwrap();
        assert!(!action.restriction().unwrap().reason().is_empty());
        assert!(action.command().is_none());
        assert_eq!(
            run_fixed(
                action,
                false,
                |_| panic!("no dialog"),
                |_, _| panic!("no executor")
            ),
            Err(GateError::Unavailable)
        );
    }
    assert!(Action::parse("other").is_none());
}
#[test]
fn canceled_denied_and_error_never_become_success() {
    assert_eq!(
        run_fixed(
            Action::QuickLook,
            false,
            |_| false,
            |_, _| panic!("not confirmed")
        ),
        Err(GateError::Canceled)
    );
    assert_eq!(
        run_fixed(
            Action::QuickLook,
            true,
            |_| panic!("root rejected"),
            |_, _| panic!("root rejected")
        ),
        Err(GateError::Elevated)
    );
    assert_eq!(
        run_fixed(Action::QuickLook, false, |_| true, |_, _| false),
        Err(GateError::Failed)
    );
}
#[test]
fn each_success_requires_a_new_confirmation_and_executes_once() {
    let mut approvals = 0;
    let mut events = vec![];
    for _ in 0..2 {
        run_fixed(
            Action::QuickLook,
            false,
            |title| {
                assert!(title.contains("Quick Look"));
                approvals += 1;
                true
            },
            |p, a| {
                events.push((p, a));
                true
            },
        )
        .unwrap();
    }
    assert_eq!((approvals, events.len()), (2, 2));
}

#[path = "../src/tauri_commands/guide_owner.rs"]
mod guide_owner;
#[test]
fn a_stopped_guide_cannot_start_queued_steps_or_cancel_unowned_ones() {
    let mut owner = guide_owner::GuideOwner::new();
    assert!(!owner.permits(Some(0)));
    let a = owner.issue().unwrap();
    assert!(owner.permits(Some(a)));
    assert!(!owner.stop(a, None)); // cancel happened before native scan acquired its slot
    assert!(!owner.permits(Some(a)));
    assert!(owner.permits(None)); // unowned scans remain usable
    let b = owner.issue().unwrap();
    assert_ne!(a, b);
    assert!(!owner.stop(a, Some(b))); // stale owner must never reach another scan
    assert!(owner.permits(Some(b)));
    assert!(owner.stop(b, Some(b))); // exact active owner
    assert!(!owner.permits(Some(b)));
}
