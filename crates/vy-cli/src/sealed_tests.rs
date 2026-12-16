//! The backlog of bilaga K, ABI 1.8 (sealed text, docs/brev/bilaga-K-forslag.md,
//! steg 2 in docs/brev/README.md): one ignored test for every sentence, named
//! for it. Each moves to the crate that builds what it holds, and loses its
//! `#[ignore]`, as that part is built; none is taken away (CLAUDE.md).

/// SPEC-K.1.1: a 1.8 client returns 108 from abi_version() and gives abi_minor 8; nothing of 1.0 to 1.7 changes (vy-abi, vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_1_1_a_1_8_client_returns_108() {
    unimplemented!("SPEC-K.1.1")
}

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

/// SPEC-K.2.2: handles 1, 2, 3 in the order the answers are laid, never twice, only for their instance; 4 096 letters, 64 talks, 16 MiB (vy-sealed, vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_2_handles_are_numbered_in_order_and_die_with_the_instance() {
    unimplemented!("SPEC-K.2.2")
}

/// SPEC-K.2.3: msg_hold answers as msg_open up to the sender's device, then the art and a handle for text, or the page's data (vy-runtime, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_3_msg_hold_answers_a_handle_and_no_text() {
    unimplemented!("SPEC-K.2.3")
}

/// SPEC-K.2.4: four pairs of width and look per letter, the width rounded down to 64 and at least 192, look 0-3, and the page's fonts never change a height (vy-sealed: a_sealed_letter_is_measured_with_the_clients_font).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_4_msg_measure_takes_four_pairs_in_a_fixed_look() {
    unimplemented!("SPEC-K.2.4")
}

/// SPEC-K.2.5: dl_letter lays a LETTER only for a measured pair, with the errors in order and nothing in the list for one that fails (vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_5_dl_letter_draws_only_at_a_measured_pair() {
    unimplemented!("SPEC-K.2.5")
}

/// SPEC-K.2.6: sem_letter binds a text, listitem or cell node of the frame to a letter (vy-runtime, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_6_sem_letter_binds_a_node_in_the_clients_tree() {
    unimplemented!("SPEC-K.2.6")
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

/// SPEC-K.2.11: msg_copy needs a press, a key or text input within 1 s (vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_11_copy_needs_a_press_and_never_reaches_the_page() {
    unimplemented!("SPEC-K.2.11")
}

/// SPEC-K.2.12: msg_drop forgets the text or the draft and the number is not used again (vy-sealed, vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_12_a_dropped_handle_is_gone() {
    unimplemented!("SPEC-K.2.12")
}

/// SPEC-K.2.13: after every frame of a case with three letters and a compose box no byte of a text or the draft is in the module's memory, and no message to the tab process carries one (vy-cli, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_13_sealed_text_never_enters_module_memory() {
    unimplemented!("SPEC-K.2.13")
}

/// SPEC-K.2.14: the imports of K count in SPEC-J.2.6's limits; MSG_SIZE comes no sooner than the next frame (vy-runtime, vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_14_the_limits_are_bilaga_js() {
    unimplemented!("SPEC-K.2.14")
}

/// SPEC-K.2.15: a case without a user gives the same handles, heights and envelopes every run (vy-cli).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_15_a_case_answers_sealed_text() {
    unimplemented!("SPEC-K.2.15")
}

/// SPEC-K.3.1: a LETTER with a foreign handle, an unmeasured pair, a look out of range or another height draws nothing (vy-render).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_3_1_a_letter_the_list_lies_about_draws_nothing() {
    unimplemented!("SPEC-K.3.1")
}

/// SPEC-K.3.2: the compose box redraws without calling the page, only in frames the window shows anyway (vy-shell, vy-cli).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_3_2_typing_does_not_change_the_pages_frame_times() {
    unimplemented!("SPEC-K.3.2")
}

/// SPEC-K.3.3: FIND draws the client's search box (vy-render).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_3_3_the_find_box_draws_the_query_and_the_count() {
    unimplemented!("SPEC-K.3.3")
}

/// SPEC-K.3.4: LETTER, COMPOSE and FIND cost as a RECT of their box; a letter is laid out once, when it is measured (vy-render, vy-sealed).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_3_4_a_letter_costs_the_page_by_its_box() {
    unimplemented!("SPEC-K.3.4")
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

/// SPEC-8.2.7: messaging {sealed: true} is valid from ABI 1.8, and a sealed manifest that asks for clipboard is not (vy-manifest).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_8_2_7_sealed_needs_abi_1_8_and_no_clipboard() {
    unimplemented!("SPEC-8.2.7")
}

/// SPEC-9.3.7: the imports of K are charged per byte they read; laying out and measuring is not charged to the page (vy-runtime).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_9_3_7_sealed_text_is_charged_per_byte_read() {
    unimplemented!("SPEC-9.3.7")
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
