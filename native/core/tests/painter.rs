//! The build fails when the Android painter cannot draw a kind of part that a page uses, or does not know a button.
#[test] fn android_draws_every_part() {
    let kt = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/android/app/src/main/kotlin/turbonzl/suite/ui/Painter.kt")).unwrap();
    for k in turbosuite_core::screens::KINDS { assert!(kt.contains(&format!("\"{k}\" ->")), "Painter.kt has nothing for \"{k}\"") }
    let core = include_str!("../src/screens.rs");
    for b in core.split("button(").skip(1).filter_map(|s| s.split('"').nth(3)).filter(|b| !b.contains('{') && !b.contains(' ')) { assert!(kt.contains(&format!("\"{b}\"")) || b.starts_with("install:"), "Painter.kt does not know the button {b}") }
}
