#![cfg(unix)]
//! scripts/version.sh names the next release: each kind bumps every crate, the lock file's own
//! crates and the changelog's Unreleased section, as the release workflow reads them.

use std::path::Path;
use std::process::Command;

/// A copy of the workspace's shape at `version`, run through `version.sh kind`: the crate's
/// Cargo.toml, the lock file and the changelog after.
fn bumped(version: &str, kind: &str) -> (String, String, String) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::copy(
        repo.join("scripts/version.sh"),
        root.join("scripts/version.sh"),
    )
    .unwrap();
    for name in ["omega-zero", "omega-ui"] {
        std::fs::create_dir_all(root.join("crates").join(name)).unwrap();
        std::fs::write(
            root.join("crates").join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n"),
        )
        .unwrap();
    }
    std::fs::write(
        root.join("Cargo.lock"),
        format!(
            "[[package]]\nname = \"omega-ui\"\nversion = \"{version}\"\n\n\
             [[package]]\nname = \"serde\"\nversion = \"{version}\"\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("CHANGELOG.md"),
        "# Changelog\n\n## Unreleased\n\n- A change.\n",
    )
    .unwrap();
    let ran = Command::new("sh")
        .arg("scripts/version.sh")
        .arg(kind)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    (
        read("crates/omega-ui/Cargo.toml"),
        read("Cargo.lock"),
        read("CHANGELOG.md"),
    )
}

#[test]
fn small_big_and_major_each_bump_their_own_place() {
    for (kind, next) in [("small", "2.8.1"), ("big", "2.9.0"), ("major", "3.0.0")] {
        let (toml, lock, changelog) = bumped("2.8.0", kind);
        assert!(
            toml.contains(&format!("version = \"{next}\"")),
            "{kind}: {toml}"
        );
        assert!(
            lock.contains(&format!("name = \"omega-ui\"\nversion = \"{next}\"")),
            "{kind}: {lock}"
        );
        assert!(
            lock.contains("name = \"serde\"\nversion = \"2.8.0\""),
            "{kind} bumped a crate not the workspace's own: {lock}"
        );
        assert!(
            changelog.contains(&format!(
                "## Unreleased\n\n## Proto-Zero {next}\n\n- A change."
            )),
            "{kind}: {changelog}"
        );
    }
}
