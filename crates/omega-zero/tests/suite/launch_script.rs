#![cfg(unix)]
//! card/System/launch_frontend.sh puts omega-zero.previous back when an update cut short left
//! a program that will not start, leaves a good one be, and gives logs of 3.0.1 and before
//! Proto-Zero's names.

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
    run(sd);
    std::fs::read(sys.join("omega-zero")).unwrap()
}

/// The launcher run on the card at `sd`. The exec at its end fails here, off the handheld:
/// what it left on the card is all asked.
fn run(sd: &Path) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../card/System/launch_frontend.sh");
    let _ = Command::new("sh")
        .arg(script)
        .env("OMEGA_ROOT", sd)
        .env("AGS_RUN", sd)
        .output()
        .unwrap();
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

#[test]
fn logs_by_the_old_names_take_proto_zeros() {
    let d = tempfile::tempdir().unwrap();
    let sd = d.path();
    std::fs::create_dir_all(sd.join("System")).unwrap();
    std::fs::write(sd.join("omega-zero.log"), "last run\n").unwrap();
    std::fs::write(sd.join("omega-zero.log.1"), "the run before\n").unwrap();
    std::fs::write(sd.join("omega-zero-session.log"), "10:00:00 exec\n").unwrap();
    run(sd);
    let read = |name: &str| std::fs::read_to_string(sd.join(name)).unwrap_or_default();
    assert_eq!(read("proto-zero.log.1"), "last run\n");
    assert!(read("proto-zero-session.log").starts_with("10:00:00 exec\n"));
    for old in [
        "omega-zero.log",
        "omega-zero.log.1",
        "omega-zero-session.log",
    ] {
        assert!(!sd.join(old).exists(), "{old} is still there");
    }
}
