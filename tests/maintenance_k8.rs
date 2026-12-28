//! No privileges, personal files, helper IPC, OS commands or live snapshots.
#[path = "../src/tauri_commands/maintenance_plan.rs"]
mod maintenance_plan;
use maintenance_plan::{Action, GateError, run_fixed};

#[test]
fn every_parked_action_denies_before_native_prompt_or_executor() {
    for id in ["dns", "snapshots", "icons"] {
        let action = Action::parse(id).expect("known parked action");
        for elevated in [false, true] {
            assert_eq!(
                run_fixed(
                    action,
                    elevated,
                    |_| panic!("no prompt"),
                    |_, _| panic!("no executor")
                ),
                Err(GateError::Unavailable)
            );
        }
        assert!(action.command().is_none());
    }
    assert!(Action::parse("other").is_none());
}

#[test]
fn reasons_describe_real_scope_and_never_promise_live_execution() {
    assert!(
        Action::parse("dns")
            .unwrap()
            .restriction()
            .unwrap()
            .reason()
            .contains("DNS")
    );
    assert!(
        Action::parse("snapshots")
            .unwrap()
            .restriction()
            .unwrap()
            .reason()
            .contains("anlık görüntü")
    );
    assert!(
        Action::parse("icons")
            .unwrap()
            .restriction()
            .unwrap()
            .reason()
            .contains("simg")
    );
    assert!(Action::QuickLook.restriction().is_none());
}

#[test]
fn no_root_maintenance_opcode_and_no_overclaim_in_ui() {
    let html = include_str!("../ui/index.html");
    assert!(html.contains("Genel simge ve küçük resim önbelleği temizlenmez"));
    let core = include_str!("../src/tauri_commands/maintenance.rs");
    assert!(core.contains("restriction()"));
    let wire = include_str!("../src/helper_protocol.rs");
    let recognized = wire
        .split("pub enum Request {")
        .nth(1)
        .unwrap()
        .split("/// Elle:")
        .next()
        .unwrap();
    for denied in [
        "Maintenance",
        "Dns",
        "Snapshot",
        "Icon",
        "Command",
        "Program",
    ] {
        assert!(
            !recognized.contains(denied),
            "reserved area must never silently become an executable wire opcode"
        );
    }
}

// A deliberately in-memory specification of the future native gate. Nothing
// in this harness is linked into a release; even success only appends an enum.
use maintenance_plan::{ReservedRight, Restriction};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    ResolverCache,
    StartupTimeMachine { volume: u128, snapshot: u128 },
    UnclassifiedSnapshot,
    WholeIconStore,
}
impl Target {
    fn right(self) -> Option<ReservedRight> {
        let action = match self {
            Self::ResolverCache => Action::Dns,
            Self::StartupTimeMachine { volume, snapshot } if volume != 0 && snapshot != 0 => {
                Action::Snapshots
            }
            _ => return None,
        };
        match action.restriction()? {
            Restriction::SignedGateMissing(right) => Some(right),
            Restriction::NoBoundedGlobalIconOperation => None,
        }
    }
}
#[derive(Clone, Copy)]
struct Approved {
    review: u64,
    right: ReservedRight,
    target: Target,
    issued: u64,
}
#[derive(Default)]
struct FakeNative {
    last_review: u64,
    outstanding: Option<Approved>,
    would_do: Vec<Target>,
}
impl FakeNative {
    // A fresh interaction invalidates any earlier ticket, even if cancelled.
    fn review(&mut self, target: Target, affirmative: bool, now: u64) -> Option<u64> {
        self.outstanding = None;
        let right = target.right()?;
        if !affirmative {
            return None;
        }
        self.last_review = self.last_review.checked_add(1)?;
        self.outstanding = Some(Approved {
            review: self.last_review,
            target,
            right,
            issued: now,
        });
        Some(self.last_review)
    }
    // One-shot consumption on success *and* failure. Fake monotonic time only.
    fn simulate(
        &mut self,
        review: u64,
        right: ReservedRight,
        observed_now: Target,
        now: u64,
    ) -> bool {
        let Some(ticket) = self.outstanding.take() else {
            return false;
        };
        if ticket.review != review
            || ticket.right != right
            || ticket.target != observed_now
            || observed_now.right() != Some(right)
            || !matches!(now.checked_sub(ticket.issued), Some(0..30))
        {
            return false;
        }
        self.would_do.push(observed_now);
        true
    }
}
#[test]
fn synthetic_review_accepts_only_matching_explicit_recent_and_once() {
    let dns = Target::ResolverCache;
    let snap = Target::StartupTimeMachine {
        volume: 10,
        snapshot: 21,
    };
    for target in [dns, snap] {
        let right = target.right().unwrap();
        let mut fake = FakeNative::default();
        assert_eq!(fake.review(target, false, 100), None);
        let id = fake.review(target, true, 100).unwrap();
        assert!(fake.simulate(id, right, target, 101));
        assert!(!fake.simulate(id, right, target, 102));
        assert_eq!(fake.would_do, vec![target]);
    }
}
#[test]
fn synthetic_negative_matrix_has_no_effect() {
    let target = Target::StartupTimeMachine {
        volume: 10,
        snapshot: 21,
    };
    let right = target.right().unwrap();
    let wrong = Target::ResolverCache.right().unwrap();
    assert_ne!(right, wrong);
    for (r, seen, at) in [
        (wrong, target, 100),
        (
            right,
            Target::StartupTimeMachine {
                volume: 11,
                snapshot: 21,
            },
            100,
        ),
        (
            right,
            Target::StartupTimeMachine {
                volume: 10,
                snapshot: 22,
            },
            100,
        ),
        (right, Target::UnclassifiedSnapshot, 100),
        (right, target, 99),
        (right, target, 130),
    ] {
        let mut fake = FakeNative::default();
        let id = fake.review(target, true, 100).unwrap();
        assert!(!fake.simulate(id, r, seen, at));
        assert!(!fake.simulate(id, right, target, 101));
        assert!(fake.would_do.is_empty());
    }
}
#[test]
fn synthetic_uncertain_targets_cancel_and_supersession_have_no_effect() {
    let mut fake = FakeNative::default();
    let d = Target::ResolverCache;
    let r = d.right().unwrap();
    for unknown in [
        Target::UnclassifiedSnapshot,
        Target::WholeIconStore,
        Target::StartupTimeMachine {
            volume: 0,
            snapshot: 2,
        },
        Target::StartupTimeMachine {
            volume: 1,
            snapshot: 0,
        },
    ] {
        let id = fake.review(d, true, 100).unwrap();
        assert_eq!(fake.review(unknown, true, 101), None);
        assert!(!fake.simulate(id, r, d, 102));
    }
    let stale = fake.review(d, true, 110).unwrap();
    let fresh = fake.review(d, true, 111).unwrap();
    assert_ne!(stale, fresh);
    assert!(!fake.simulate(stale, r, d, 112));
    let last = fake.review(d, true, 113).unwrap();
    assert_eq!(fake.review(d, false, 114), None);
    assert!(!fake.simulate(last, r, d, 115));
    assert!(fake.would_do.is_empty());
}
