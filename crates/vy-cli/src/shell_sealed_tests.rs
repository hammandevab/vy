//! The window's part of sealed text (SPEC appendix K) that stands apart
//! from a page: what the client remembers of a sealed origin. Here and not
//! in `vy-shell`, as the window's other tests of Brev are, since that crate
//! is near its size (SPEC-12.3.1).

use vy_shell::grants::GrantStore;

/// SPEC-K.2.1, SPEC-9.5.7, beslut 24: once a sealed page has run at an
/// origin the client remembers it beside the user's answers, in the same
/// file, across a restart and whatever else the file holds; an origin is
/// remembered only for itself, and nothing in the file is lost with it.
#[test]
fn a_sealed_origin_stays_sealed_after_an_update_without_sealed() {
    let dir = std::env::temp_dir().join(format!("vy-sealed-origin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("grants.txt");
    let mut store = GrantStore::open(&path);
    store.set("vy://brev.exempel", "net", true);
    assert!(!store.is_sealed("vy://brev.exempel"));
    store.seal("vy://brev.exempel");
    store.seal("");
    assert!(store.is_sealed("vy://brev.exempel"));
    let again = GrantStore::open(&path);
    assert!(
        again.is_sealed("vy://brev.exempel"),
        "kept across a restart"
    );
    assert!(!again.is_sealed("vy://annan.exempel"));
    assert!(!again.is_sealed(""));
    assert_eq!(again.decision("vy://brev.exempel", "net"), Some(true));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.lines().any(|l| l == "vy://brev.exempel\tsealed"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
