#[path = "../src/illustration/rig.rs"]
mod rig;

use eframe::egui::Vec2;

#[test]
fn reduce_motion_produces_static_identity_transforms() {
    let (offset, rot, scale, opacity) = rig::layer_transform("particles", 10.5, 0.4, true);
    assert_eq!(offset, Vec2::ZERO);
    assert_eq!(rot, 0.0);
    assert_eq!(scale, 1.0);
    assert_eq!(opacity, 1.0);
}

#[test]
fn particles_cycle_periodically_when_animating() {
    let (offset1, _, _, _) = rig::layer_transform("particles", 0.0, 0.0, false);
    let (offset2, _, _, _) = rig::layer_transform("particles", 1.0, 0.0, false);
    assert_ne!(offset1, offset2, "particles should drift over time");

    let (offset3, _, _, _) = rig::layer_transform("particles", 3.0, 0.0, false);
    assert_eq!(
        offset1, offset3,
        "particles cycle periodically back to origin"
    );
}

#[test]
fn progress_clamps_nan_and_out_of_bounds() {
    let (_, _, scale_nan, _) = rig::layer_transform("progress", 0.0, f32::NAN, false);
    assert_eq!(scale_nan, 0.0);

    let (_, _, scale_neg, _) = rig::layer_transform("progress", 0.0, -0.5, false);
    assert_eq!(scale_neg, 0.0);

    let (_, _, scale_max, _) = rig::layer_transform("progress", 0.0, 1.5, false);
    assert_eq!(scale_max, 1.0);
}

#[test]
fn sparkles_twinkle_smoothly() {
    let (_, _, s1, o1) = rig::layer_transform("sparkles", 0.0, 0.0, false);
    let (_, _, s2, o2) = rig::layer_transform("sparkles", 0.5, 0.0, false);
    assert!(s1 > 0.0 && s2 > 0.0);
    assert!(o1 > 0.0 && o2 > 0.0);
    assert_ne!(s1, s2, "sparkle scale should oscillate over time");
    assert_ne!(o1, o2, "sparkle opacity should oscillate over time");
}

#[test]
fn actor_sweeps_and_bobs() {
    let (off, rot, _, _) = rig::layer_transform("actor", 1.0, 0.0, false);
    assert!(off.y.abs() > 0.1, "actor bob should be non-zero");
    assert!(rot.abs() > 0.01, "actor wiggle should be non-zero");
}

#[test]
fn static_layers_produce_identity() {
    let (off, rot, scale, opacity) = rig::layer_transform("background", 10.0, 0.5, false);
    assert_eq!(off, Vec2::ZERO);
    assert_eq!(rot, 0.0);
    assert_eq!(scale, 1.0);
    assert_eq!(opacity, 1.0);

    let (off, rot, scale, opacity) = rig::layer_transform("subject", 10.0, 0.5, false);
    assert_eq!(off, Vec2::ZERO);
    assert_eq!(rot, 0.0);
    assert_eq!(scale, 1.0);
    assert_eq!(opacity, 1.0);
}

#[test]
fn reduce_motion_preserves_clamped_progress() {
    let (_, _, scale, _) = rig::layer_transform("progress", 10.0, 0.65, true);
    assert_eq!(scale, 0.65);

    let (_, _, scale_nan, _) = rig::layer_transform("progress", 10.0, f32::NAN, true);
    assert_eq!(scale_nan, 0.0);
}

#[test]
fn negative_and_nan_time_handled_safely() {
    let (off_nan, rot_nan, scale_nan, op_nan) = rig::layer_transform("actor", f32::NAN, 0.5, false);
    assert!(!off_nan.y.is_nan());
    assert!(!rot_nan.is_nan());
    assert!(!scale_nan.is_nan());
    assert!(!op_nan.is_nan());

    let (off_inf, rot_inf, scale_inf, op_inf) =
        rig::layer_transform("actor", f32::INFINITY, 0.5, false);
    assert!(!off_inf.y.is_nan());
    assert!(!rot_inf.is_nan());
    assert!(!scale_inf.is_nan());
    assert!(!op_inf.is_nan());

    let (off_neg, rot_neg, scale_neg, op_neg) = rig::layer_transform("particles", -2.0, 0.5, false);
    assert!(!off_neg.y.is_nan());
    assert!(!rot_neg.is_nan());
    assert!(!scale_neg.is_nan());
    assert!(!op_neg.is_nan());
}
