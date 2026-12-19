//! Granskning 0135 (docs/reviews/0135-brev-0134.md), fynd 3: when the
//! window holds back a text because it is a letter the client copied
//! (SPEC-K.2.11), it says so in its own row for a few seconds, where the
//! page cannot draw. The shell, the wallet and the page are those of
//! `review_0116`.

use crate::review_0116::{self as r, LETTER, V};
use vy_abi::modifier;
use vy_shell::chrome;
use vy_shell::shell::Shell;

/// Whether the client's row says that a copied letter was not pasted.
fn says(shell: &mut Shell) -> bool {
    shell.frame();
    shell.layout().withheld.is_some()
}

/// SPEC-11.3.13: Ctrl+V with a letter the client copied gives the page
/// nothing (SPEC-K.2.11), and the address field of that tab says so for
/// four seconds, in the words the sentence gives; so does the same text
/// from the input method. Other text says nothing.
#[test]
fn spec_11_3_13_a_copied_letter_held_back_is_said_in_the_clients_row() {
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../SPEC.md"));
    let spec = spec.unwrap();
    let sentence = spec
        .lines()
        .find(|l| l.starts_with("- **[SPEC-11.3.13]**"))
        .unwrap();
    for words in [chrome::WITHHELD, chrome::WITHHELD_SHORT] {
        assert!(sentence.contains(&format!("\"{words}\"")), "{words}");
    }
    let (mut shell, tab, dir) = r::holding_a_letter("0135-said");
    r::copied(&mut shell, tab);
    assert!(!says(&mut shell));
    shell.key(V, true, modifier::CTRL, false);
    shell.key(V, false, modifier::CTRL, false);
    r::pump(&mut shell);
    assert!(says(&mut shell), "Ctrl+V");
    // In the tab where it was held back (granskning 0140, fynd 5).
    let other = shell.open_tab(None);
    assert!(!says(&mut shell), "in another tab");
    shell.switch_tab(false);
    assert!(says(&mut shell), "back in the tab");
    shell.close_tab(other);
    shell.advance_clock(3_500);
    shell.poll();
    assert!(says(&mut shell), "gone too soon");
    shell.advance_clock(1_000);
    shell.poll();
    assert!(!says(&mut shell), "it stays");

    shell.text_input(LETTER);
    r::pump(&mut shell);
    assert!(says(&mut shell), "the input method");
    shell.advance_clock(5_000);
    shell.poll();
    let before = r::lines(&shell, tab).len();
    shell.text_input("ab12");
    r::pump(&mut shell);
    assert!(!says(&mut shell), "other text");
    assert_eq!(
        r::lines(&shell, tab).len(),
        before + 1,
        "other text is given"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
