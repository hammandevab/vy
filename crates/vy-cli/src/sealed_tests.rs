//! The backlog of bilaga K, ABI 1.8 (sealed text, docs/brev/bilaga-K-forslag.md,
//! steg 2 in docs/brev/README.md): one ignored test for every sentence, named
//! for it. Each moves to the crate that builds what it holds, and loses its
//! `#[ignore]`, as that part is built; none is taken away (CLAUDE.md).

/// SPEC-K.1.2: the 1.8 listing is locked to its SHA-256 once a client with it is released (abi_doc).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_1_2_bilaga_k_is_frozen_with_its_first_release() {
    unimplemented!("SPEC-K.1.2")
}

/// SPEC-K.2.1: msg_open and msg_seal with art 0 answer E_DENIED to a sealed page and to every later page of its origin; the imports of K answer E_DENIED to a page that is not sealed (vy-shell, vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_1_a_sealed_origin_gets_no_plain_text() {
    unimplemented!("SPEC-K.2.1")
}

/// SPEC-K.2.7: msg_talk asks as msg_seal does and answers a talk's handle and the recipient's device (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_7_msg_talk_asks_as_msg_seal_does() {
    unimplemented!("SPEC-K.2.7")
}

/// SPEC-K.2.8: Enter in the compose box seals the draft as art 0, empties the box and gives the page MSG_SENT (vy-sealed, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_8_enter_in_the_compose_box_seals_as_text() {
    unimplemented!("SPEC-K.2.8")
}

/// SPEC-K.2.9: only MSG_SHOW for the hit the user goes to (vy-sealed, vy-cli).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_9_search_results_are_drawn_never_returned() {
    unimplemented!("SPEC-K.2.9")
}

/// SPEC-K.2.10: msg_forward needs a press and a yes in the client's row every time (vy-cli brev_shell_tests).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_10_forward_asks_in_the_clients_row_every_time() {
    unimplemented!("SPEC-K.2.10")
}

/// SPEC-K.2.13: after every frame of a case with three letters and a compose box no byte of a text or the draft is in the module's memory, and no message to the tab process carries one (vy-cli, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_13_sealed_text_never_enters_module_memory() {
    unimplemented!("SPEC-K.2.13")
}

/// SPEC-K.2.15: a case without a user gives the same handles, heights and envelopes every run (vy-cli).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_15_a_case_answers_sealed_text() {
    unimplemented!("SPEC-K.2.15")
}

/// SPEC-K.3.2: the compose box redraws without calling the page, only in frames the window shows anyway (vy-shell, vy-cli).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_3_2_typing_does_not_change_the_pages_frame_times() {
    unimplemented!("SPEC-K.3.2")
}

/// SPEC-K.4.1: no key but Escape, no text and no IME event reach the page while a COMPOSE or FIND node has focus (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_4_1_the_compose_box_takes_the_keys() {
    unimplemented!("SPEC-K.4.1")
}

/// SPEC-K.4.2: the page draws the focus ring around the box (modules/brev).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_4_2_the_page_draws_the_focus_ring() {
    unimplemented!("SPEC-K.4.2")
}

/// SPEC-K.4.3: the client draws a selection in a LETTER and copies it on Ctrl+C; the page never learns what is selected (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_4_3_a_selection_is_copied_by_the_client() {
    unimplemented!("SPEC-K.4.3")
}

/// SPEC-K.5.1: the tree the client gives the system has the texts, marked sealed; the page's tree has none (vy-shell, vy-cli --dump-semantic).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_5_1_the_exposed_tree_has_the_text_and_the_pages_tree_does_not() {
    unimplemented!("SPEC-K.5.1")
}

/// SPEC-9.5.7: sealed text is per instance, never on disk and never in a devtools recording; sealed origins are kept beside the grants (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_9_5_7_sealed_text_is_never_on_disk() {
    unimplemented!("SPEC-9.5.7")
}

/// SPEC-10.4.3: a textbox bound only to a COMPOSE or FIND does not need ime (vy-cli conformance).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_10_4_3_a_compose_textbox_needs_no_ime() {
    unimplemented!("SPEC-10.4.3")
}

/// SPEC-11.3.12: the client's boxes in the fixed look and the page's colour, with the client's caret and selection (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_11_3_12_the_boxes_are_drawn_in_the_fixed_look() {
    unimplemented!("SPEC-11.3.12")
}
