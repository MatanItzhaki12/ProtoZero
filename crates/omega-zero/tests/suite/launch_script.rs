#![cfg(unix)]
//! card/System/launch_frontend.sh puts omega-zero.previous back when an update cut short left
//! a program that will not start, and leaves a good one be.

use std::path::Path;
use std::process::Command;

/// The card's omega-zero after the launcher ran with `program` and `previous` on it.
fn launched(program: &[u8], previous: &[u8]) -> Vec<u8> {
    let d = tempfile::tempdir().unwrap();
    let sd = d.path();
    let sys = sd.join("System");
    std::fs::create_dir_all(&sys).unwrap();
    std::fs::write(sys.join("omega-zero"), program).unwrap();
    std::fs::write(sys.join("omega-zero.previous"), previous).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../card/System/launch_frontend.sh");
    // the exec at its end fails here, off the handheld: what it left on the card is all asked
    let _ = Command::new("sh")
        .arg(script)
        .env("OMEGA_ROOT", sd)
        .env("AGS_RUN", sd)
        .output()
        .unwrap();
    std::fs::read(sys.join("omega-zero")).unwrap()
}

#[test]
fn a_program_that_will_not_start_is_replaced_by_the_one_before() {
    let previous = b"\x7fELF the one before".to_vec();
    assert_eq!(launched(&[0; 64], &previous), previous);
}

#[test]
fn a_good_program_is_left_as_it_is() {
    let program = b"\x7fELF the new one".to_vec();
    assert_eq!(launched(&program, b"\x7fELF the one before"), program);
}
