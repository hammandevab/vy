//! The frozen, human-readable listing of ABI 1.0 (`docs/ABI-1.0.md`),
//! generated from `vy-abi` so that it can never drift from the constants
//! the host and the modules are built against (SPEC-5.3.5).
//!
//! `vy-cli abi-dump` prints it; `tests::spec_5_3_5_abi_listing_is_frozen`
//! regenerates it and fails when the committed file differs, which makes
//! the file a gate: a change to `vy-abi` is a change to the listing, in the
//! same commit, and after the freeze no such commit is allowed within 1.x.

use std::fmt::Write;
use vy_abi::{
    button, cap, err, event, font, key, level, limits, m3, method, modifier, op, role, sprite,
    weight, Sig,
};

/// Path of the listing relative to the repository root.
pub const PATH: &str = "docs/ABI-1.0.md";

fn signature(s: &Sig) -> String {
    match s.result {
        Some(r) => format!("`{}({}) -> {}`", s.name, s.args, r.name()),
        None => format!("`{}({})`", s.name, s.args),
    }
}

fn wasm_types(s: &Sig) -> String {
    let params: Vec<&str> = s.params.iter().map(|t| t.name()).collect();
    match s.result {
        Some(r) => format!("({}) -> {}", params.join(", "), r.name()),
        None => format!("({})", params.join(", ")),
    }
}

/// The listing as Markdown, byte for byte what `docs/ABI-1.0.md` holds.
pub fn abi_listing() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.0 – fryst förteckning");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump`; testet `spec_5_3_5_abi_listing_is_frozen` \\\n\
         i `vy-cli` fallerar när filen avviker från konstanterna. Varje signatur, nummer och kod här \\\n\
         ändras aldrig inom 1.x (SPEC-5.3.5, SPEC-A.1.1, SPEC-A.2.1, SPEC-A.3.1, SPEC-A.4.1, SPEC-A.5.1, \\\n\
         SPEC-C.1.1). Normativ text och motiveringar står i `SPEC.md`; detta är registret."
    );
    let _ = writeln!(w);
    // The listing is of 1.0 whatever minor version this build carries: a
    // 1.0 client answers 100 (SPEC-5.2.1), a 1.1 client 101 (SPEC-D.1.1).
    let _ = writeln!(w, "- ABI-version: 1.0 (`abi_version()` returnerar 100).");
    let _ = writeln!(
        w,
        "- Importnamnrymd: `{}` (SPEC-4.2.2). Exporterat minne: `memory` (SPEC-4.2.1).",
        vy_abi::IMPORT_MODULE
    );
    let _ = writeln!(
        w,
        "- Typer: wasm-primitiver `i32`, `i64`, `f32`. Strängar och buffertar är `(ptr: i32, len: i32)` i \\\n\
         modulens linjära minne, UTF-8 utan nollterminering. Statuskod: 0 = ok, negativ = fel enligt \\\n\
         tabellen nedan; en `i64` som packar två mått (× 100) är aldrig negativ, så ett negativt \\\n\
         värde är alltid en felkod (SPEC-5.2.5)."
    );
    let _ = writeln!(w);

    let _ = writeln!(w, "## Exporter ({})", vy_abi::EXPORTS.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Funktion | Wasm-typ | Spec |");
    let _ = writeln!(w, "| --- | --- | --- |");
    for (i, s) in vy_abi::EXPORTS.iter().enumerate() {
        let _ = writeln!(
            w,
            "| {} | `{}` | SPEC-5.1.{} |",
            signature(s),
            wasm_types(s),
            i + 1
        );
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- |");
    for s in vy_abi::IMPORTS {
        let group = match s.name {
            "abi_version" | "log" | "request_frame" | "exit" => "livscykel (SPEC-5.2.1)",
            n if n.starts_with("dl_") => "display list (SPEC-5.2.3)",
            n if n.starts_with("text_") => "text (SPEC-5.2.5)",
            "key_down" | "ime_begin" | "ime_end" => "input (SPEC-5.2.6)",
            n if n.starts_with("fetch_") => "nätverk, capability `net` (SPEC-5.2.7)",
            n if n.starts_with("state_") => "lagring, capability `storage` (SPEC-5.2.9)",
            "navigate" | "link_register" => "navigering (SPEC-5.2.10)",
            "now_ms" | "random" => "tid och slump (SPEC-5.2.11)",
            n if n.starts_with("clipboard_") => "urklipp, capability `clipboard` (SPEC-5.2.12)",
            "sem_node" => "semantik (SPEC-5.2.13)",
            _ => "-",
        };
        let _ = writeln!(w, "| {} | `{}` | {group} |", signature(s), wasm_types(s));
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Statuskoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Kod | Namn |");
    let _ = writeln!(w, "| --- | --- |");
    for (code, name) in err::ALL {
        let _ = writeln!(w, "| {code} | `{name}` |");
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Argumentvärden");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "`log.level` (`vy_abi::level`, SPEC-5.2.1); ett annat värde loggas som {} (`{}`):",
        level::MAX,
        level::name(level::MAX)
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nivå | Namn |");
    let _ = writeln!(w, "| --- | --- |");
    for (i, name) in level::NAMES.iter().enumerate() {
        let _ = writeln!(w, "| {i} | `{name}` |");
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "`fetch_begin.method` (`vy_abi::method`, SPEC-5.2.7); ett annat värde ger `E_ARG` utan \\\n\
         nätverksanrop:"
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Värde | Metod |");
    let _ = writeln!(w, "| --- | --- |");
    for (i, name) in method::NAMES.iter().enumerate() {
        let _ = writeln!(w, "| {i} | `{name}` |");
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "`text_style.font_resource_id` under 0 är en inbyggd typsnittsroll (`vy_abi::font`, \\\n\
         SPEC-6.4.2); 0 är modulen och ett positivt id en typsnittsresurs i paketet (SPEC-4.5.1):"
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Resurs-id | Roll |");
    let _ = writeln!(w, "| --- | --- |");
    for (i, name) in font::NAMES.iter().enumerate() {
        let _ = writeln!(w, "| {} | `{name}` |", -(i as i32) - 1);
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "`text_style.weight` är {}–{} som i CSS ({} normal, {} fet; `vy_abi::weight`); ett värde \\\n\
         utanför klampas, och värden ritar med det snitt vars vikt ligger närmast, vid lika avstånd \\\n\
         det tyngre (SPEC-5.2.5).",
        weight::MIN,
        weight::MAX,
        weight::NORMAL,
        weight::BOLD
    );
    let _ = writeln!(w);

    let _ = writeln!(w, "## Händelsetyper (`kind` i `vy_event`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Kind | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in event::ALL {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Tangenter värden själv agerar på (USB HID, `vy_abi::key`): Tab {} ({:#04X}; blir `FOCUS` och når \\\n\
         aldrig modulen, bakåt med Skift som modifierarbit {}; skifttangenterna är {} vänster och {} \\\n\
         höger), Enter {} ({:#04X}) och Escape {} ({:#04X}) (levereras som `KEY_DOWN`) (SPEC-10.3.1).",
        key::TAB,
        key::TAB,
        modifier::SHIFT,
        key::SHIFT_LEFT,
        key::SHIFT_RIGHT,
        key::ENTER,
        key::ENTER,
        key::ESCAPE,
        key::ESCAPE
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "## Pekarknappar (`c` i `POINTER_DOWN` och `POINTER_UP`; bitar i `POINTER_MOVE`)"
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Knapp | Namn | Bit i `POINTER_MOVE.c` |");
    let _ = writeln!(w, "| --- | --- | --- |");
    for b in 1..=button::MAX {
        let _ = writeln!(
            w,
            "| {b} | {} | {} |",
            button::name(b).unwrap_or("?"),
            button::mask(b)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "`POINTER_DOWN` och `POINTER_UP` bär knappen i `c`; `POINTER_MOVE` bär en mask där bit \\\n\
         `n − 1` är satt för varje nedtryckt knapp `n` (`vy_abi::button`, SPEC-A.2.2)."
    );
    let _ = writeln!(w);

    let _ = writeln!(w, "## Semantiska roller");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Roll | Namn | Fokuserbar |");
    let _ = writeln!(w, "| --- | --- | --- |");
    for r in 1..=role::MAX {
        let _ = writeln!(
            w,
            "| {r} | `{}` | {} |",
            role::name(r).unwrap_or("?"),
            if role::is_focusable(r) { "ja" } else { "nej" }
        );
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Capability-id (`a` i `CAPABILITY`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Id | Capability |");
    let _ = writeln!(w, "| --- | --- |");
    for (i, name) in cap::NAMES.iter().enumerate() {
        let _ = writeln!(w, "| {} | `{name}` |", i + 1);
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Modifierarbitar");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Bit | Tangent |");
    let _ = writeln!(w, "| --- | --- |");
    for (bit, name) in modifier::ALL {
        let _ = writeln!(w, "| {bit} | {name} |");
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Display list-opkoder");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Varje post är en `u8`-opkod följd av fasta fält, little-endian; koordinater `f32` i logiska \\\n\
         pixlar, färger `u32` som `0xRRGGBBAA`; `fit` är 0 cover, 1 contain, 2 stretch; \\\n\
         path-kommandon är 9 byte (`u8` typ: 0 moveTo, 1 lineTo, 2 quadTo, 3 close; två `f32`) \\\n\
         (SPEC-C.1.1, SPEC-C.1.2)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in op::ALL {
        let _ = writeln!(
            w,
            "| {:#04X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let reserved: Vec<String> = op::RESERVED.iter().map(|c| format!("{c:#04X}")).collect();
    let _ = writeln!(
        w,
        "\nReserverade och aldrig använda i 1.x: {}.",
        reserved.join(", ")
    );
    let _ = writeln!(w);

    let _ = writeln!(w, "## Gränser (`vy_abi::limits`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Konstant | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows: [(&str, u64, &str); 25] = [
        (
            "MAX_OPS_PER_FRAME",
            limits::MAX_OPS_PER_FRAME.into(),
            "opkoder per frame (SPEC-6.1.6)",
        ),
        (
            "MAX_CLIP_DEPTH",
            limits::MAX_CLIP_DEPTH.into(),
            "klippstackens djup (SPEC-6.1.4)",
        ),
        (
            "FRAME_BUDGET_MS",
            limits::FRAME_BUDGET_MS.into(),
            "logisk tid per `vy_frame` (SPEC-5.3.3)",
        ),
        (
            "MAX_MEMORY_PAGES",
            limits::MAX_MEMORY_PAGES.into(),
            "största `memory_max` i wasm-sidor (SPEC-8.1.3)",
        ),
        (
            "MAX_IMAGE_SIDE_PX",
            limits::MAX_IMAGE_SIDE_PX.into(),
            "bildsida i pixlar (SPEC-6.5.1)",
        ),
        (
            "MAX_LOG_BYTES",
            limits::MAX_LOG_BYTES.into(),
            "`log`-meddelande (SPEC-9.3.2)",
        ),
        (
            "MAX_TEXT_BYTES",
            limits::MAX_TEXT_BYTES.into(),
            "`dl_text`, `text_measure`, `text_caret` (SPEC-9.3.2)",
        ),
        (
            "MAX_PATH_BYTES",
            limits::MAX_PATH_BYTES.into(),
            "`dl_path` (SPEC-9.3.2)",
        ),
        (
            "MAX_SEM_TEXT_BYTES",
            limits::MAX_SEM_TEXT_BYTES.into(),
            "`sem_node`-text (SPEC-9.3.2)",
        ),
        (
            "MAX_URL_BYTES",
            limits::MAX_URL_BYTES.into(),
            "`navigate`, `link_register`, `fetch_begin`-URL (SPEC-9.3.2)",
        ),
        (
            "MAX_FETCH_BODY_BYTES",
            limits::MAX_FETCH_BODY_BYTES.into(),
            "`fetch_begin`-kropp (SPEC-9.3.2)",
        ),
        (
            "MAX_FETCH_RESPONSE_BYTES",
            limits::MAX_FETCH_RESPONSE_BYTES.into(),
            "buffrad svarskropp, annars `E_TOO_LARGE` (SPEC-5.2.7)",
        ),
        (
            "MAX_OPEN_FETCHES",
            limits::MAX_OPEN_FETCHES.into(),
            "öppna nätverksanrop, därefter `E_RATE` (SPEC-5.2.7)",
        ),
        (
            "MAX_STATE_KEY_BYTES",
            limits::MAX_STATE_KEY_BYTES.into(),
            "`state_*`-nyckel (SPEC-9.3.2)",
        ),
        (
            "MAX_STATE_VALUE_BYTES",
            limits::MAX_STATE_VALUE_BYTES.into(),
            "`state_put`-värde (SPEC-9.3.2)",
        ),
        (
            "MAX_CLIPBOARD_BYTES",
            limits::MAX_CLIPBOARD_BYTES.into(),
            "`clipboard_write` (SPEC-9.3.2)",
        ),
        (
            "MAX_SEM_NODES_PER_FRAME",
            limits::MAX_SEM_NODES_PER_FRAME.into(),
            "semantiska noder per frame (SPEC-9.3.2)",
        ),
        (
            "MAX_FRAME_TEXT_BYTES",
            limits::MAX_FRAME_TEXT_BYTES.into(),
            "text i träd och display list per frame (SPEC-9.3.2)",
        ),
        (
            "MAX_LINKS_PER_FRAME",
            limits::MAX_LINKS_PER_FRAME.into(),
            "länkar per frame (SPEC-9.3.2)",
        ),
        (
            "fit::MAX",
            vy_abi::fit::MAX as u64,
            "högsta `fit` (SPEC-5.2.3)",
        ),
        (
            "cap::MAX",
            cap::MAX as u64,
            "högsta capability-id (SPEC-A.4.1)",
        ),
        (
            "level::MAX",
            level::MAX as u64,
            "högsta `log.level`; högre klampas hit (SPEC-5.2.1)",
        ),
        (
            "method::MAX",
            method::MAX as u64,
            "högsta `fetch_begin.method` (SPEC-5.2.7)",
        ),
        (
            "button::MAX",
            button::MAX as u64,
            "högsta pekarknapp (SPEC-A.2.2)",
        ),
        (
            "weight::MAX",
            weight::MAX as u64,
            "tyngsta `text_style.weight`; `weight::MIN` är 1 (SPEC-5.2.5)",
        ),
    ];
    for (name, value, meaning) in rows {
        let _ = writeln!(w, "| `{name}` | {value} | {meaning} |");
    }
    out
}

/// Path of the listing of what ABI 1.1 adds, relative to the repository
/// root.
pub const PATH_1_1: &str = "docs/ABI-1.1.md";

/// What ABI 1.1 adds to the 1.0 listing, as Markdown: byte for byte what
/// `docs/ABI-1.1.md` holds (SPEC-D.1.1). Frozen since v0.4.0 (SPEC-D.1.2):
/// the file is pinned to its digest as the 1.0 listing is
/// (`tests::spec_d_1_2_abi_1_1_listing_is_frozen`).
pub fn abi_1_1_listing() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.1 – tillägg till 1.0");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.1`; testet \\\n\
         `spec_d_1_2_abi_1_1_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` gäller oförändrat; det här är det 1.1 lägger till, \\\n\
         och varje signatur, nummer, fält, gräns och tal här ändras aldrig inom 1.x (SPEC-D.1.2). \\\n\
         Normativ text står i `SPEC.md` bilaga D; detta är registret."
    );
    let _ = writeln!(w);
    // The version 1.1 was frozen with, whatever this build carries: the
    // listing of 1.1 is the same in a 1.2 client (SPEC-E.1.1).
    let _ = writeln!(
        w,
        "- ABI-version: 1.1 (`abi_version()` returnerar 101; `vy_init` får `abi_minor` 1)."
    );
    let _ = writeln!(w);

    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_1.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for (i, s) in vy_abi::IMPORTS_1_1.iter().enumerate() {
        let group = match s.name {
            "dl_sprite" => "display list (SPEC-D.2.1)",
            "m3_model" => "3D-lagrets modeller (SPEC-D.5.1)",
            "m3_drop" => "3D-lagrets modeller (SPEC-D.5.2)",
            "dl_scene" => "display list, 3D-lagret (SPEC-D.5.3)",
            "dl_mesh" => "display list, 3D-lagret (SPEC-D.5.4)",
            other => unreachable!("an import of 1.1 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            vy_abi::IMPORTS.len() + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Display list-opkoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in op::ADDED_1_1 {
        let _ = writeln!(
            w,
            "| {:#04X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let _ = writeln!(w);

    let _ = writeln!(w, "## Argumentvärden");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Argument | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let _ = writeln!(
        w,
        "| `dl_sprite.flags` | {} | spegla vågrätt (SPEC-D.3.3) |",
        sprite::MIRROR_X
    );
    let _ = writeln!(
        w,
        "| `dl_sprite.flags` | {} | spegla lodrätt (SPEC-D.3.3) |",
        sprite::MIRROR_Y
    );
    for (bit, means) in [
        (m3::UNLIT, "`olyst`: utan ljus och skugga (SPEC-D.7.4)"),
        (m3::CASTS, "kastar skugga (SPEC-D.7.5)"),
        (m3::RECEIVES, "tar emot skugga (SPEC-D.7.5)"),
    ] {
        let _ = writeln!(w, "| `dl_mesh.flags` | {bit} | {means} |");
    }
    let _ = writeln!(w);

    // What a page writes into its own memory for the imports to read:
    // the bytes are the page's, so their order is as frozen as an
    // opcode's (granskning 0045, fynd 7).
    let _ = writeln!(w, "## Det sidan lägger i minnet");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Läses av | Fält, little-endian | Byte |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let _ = writeln!(
        w,
        "| `m3_model` (SPEC-D.5.1) | {} | {} + {}·n + 2·k |",
        m3::MODEL_FIELDS,
        m3::MODEL_HEADER_BYTES,
        m3::VERTEX_BYTES
    );
    let _ = writeln!(
        w,
        "| ett hörn (SPEC-D.5.1) | {} | {} |",
        m3::VERTEX_FIELDS,
        m3::VERTEX_BYTES
    );
    let _ = writeln!(
        w,
        "| `dl_scene` (SPEC-D.5.3) | fälten i `SCENE` efter opkoden | {} |",
        m3::SCENE_ARG_BYTES
    );
    let _ = writeln!(
        w,
        "| `dl_mesh` (SPEC-D.5.4) | {} | {} |",
        m3::MESH_ARG_FIELDS,
        m3::MESH_ARG_BYTES
    );
    let _ = writeln!(w);

    // What the 3D layer's imports read and how much there may be: with
    // these in the listing, the digest that freezes it notices when one
    // of them changes (granskning före frysningen, sprites, bör 3).
    let _ = writeln!(w, "## Gränser (`vy_abi::m3`, `vy_abi::sprite`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Konstant | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows: [(&str, String, &str); 19] = [
        (
            "MODEL_HEADER_BYTES",
            m3::MODEL_HEADER_BYTES.to_string(),
            "en modells huvud: `n`, `k` (SPEC-D.5.1)",
        ),
        (
            "VERTEX_BYTES",
            m3::VERTEX_BYTES.to_string(),
            "ett hörn (SPEC-D.5.1)",
        ),
        (
            "MAX_VERTICES",
            m3::MAX_VERTICES.to_string(),
            "hörn i en modell (SPEC-D.5.1)",
        ),
        (
            "MAX_INDICES",
            m3::MAX_INDICES.to_string(),
            "index i en modell (SPEC-D.5.1)",
        ),
        (
            "MAX_MODEL_BYTES",
            m3::MAX_MODEL_BYTES.to_string(),
            "största `len` till `m3_model` (SPEC-D.5.1)",
        ),
        (
            "MAX_MAGNITUDE",
            format!("{}", m3::MAX_MAGNITUDE),
            "största belopp av ett läge, en normal, en bildkoordinat, ett matristal eller ett scenvärde: 2^20 (SPEC-D.5.1, SPEC-D.5.4, SPEC-D.6.1)",
        ),
        (
            "LAST_MODEL_ID",
            m3::LAST_MODEL_ID.to_string(),
            "det sista id `m3_model` ger: 2^31 − 1 (SPEC-D.5.1)",
        ),
        (
            "MAX_MODELS",
            m3::MAX_MODELS.to_string(),
            "levande modeller i en instans (SPEC-D.4.4)",
        ),
        (
            "MAX_MODELS_BYTES",
            m3::MAX_MODELS_BYTES.to_string(),
            "byte av levande modeller i en instans (SPEC-D.4.4)",
        ),
        (
            "MAX_MESHES",
            m3::MAX_MESHES.to_string(),
            "`MESH` i en lista (SPEC-D.4.3)",
        ),
        (
            "MAX_TRIANGLES",
            m3::MAX_TRIANGLES.to_string(),
            "trianglar i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3)",
        ),
        (
            "MAX_LIST_VERTICES",
            m3::MAX_LIST_VERTICES.to_string(),
            "hörn i en listas modeller, räknade en gång för varje `MESH` (SPEC-D.4.3)",
        ),
        (
            "SCENE_ARG_BYTES",
            m3::SCENE_ARG_BYTES.to_string(),
            "byte `dl_scene` läser (SPEC-D.5.3)",
        ),
        (
            "MESH_ARG_BYTES",
            m3::MESH_ARG_BYTES.to_string(),
            "byte `dl_mesh` läser (SPEC-D.5.4)",
        ),
        (
            "MAX_IMAGE_SIDE",
            m3::MAX_IMAGE_SIDE.to_string(),
            "största sida av en bild på en `MESH` (SPEC-D.5.4)",
        ),
        (
            "MAX_COLOUR",
            format!("{}", m3::MAX_COLOUR),
            "största kanal i `tint`, `sun`, `sky`, `ground` och `fog`; `clear`, `gloss` och `fog_most` är högst 1 (SPEC-D.5.4, SPEC-D.6.1)",
        ),
        (
            "MIN_NEAR, MIN_SHADOW_SIZE",
            format!("{:e}", m3::MIN_NEAR),
            "minsta `near`, `shadow_r` och `shadow_reach`: 2^-20 (SPEC-D.6.1)",
        ),
        (
            "sprite::MAX_MAGNITUDE",
            format!("{}", f64::from(sprite::MAX_MAGNITUDE)),
            "största belopp av `x`, `y`, `w` och `h` i en `SPRITE` som ritas: 2^24 (SPEC-D.3.4)",
        ),
        (
            "sprite::MAX_EDGE",
            format!("{}", f64::from(sprite::MAX_EDGE)),
            "största belopp av en kant i fysiska pixlar i en `SPRITE` som ritas: 2^31 (SPEC-D.3.4)",
        ),
    ];
    for (name, value, means) in rows {
        let _ = writeln!(w, "| `{name}` | {value} | {means} |");
    }
    let _ = writeln!(w);

    // The numbers of the drawing rules. The rules themselves are the
    // text of SPEC-D.7; with their numbers here, the digest of this
    // listing notices when one changes in the code.
    let _ = writeln!(w, "## Ritreglernas tal (`vy_abi::m3`, SPEC-D.7)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Konstant | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let samples = m3::SAMPLES
        .iter()
        .map(|(x, y)| format!("({x}, {y})"))
        .collect::<Vec<_>>()
        .join(", ");
    let rules: [(&str, String, &str); 6] = [
        (
            "SAMPLES",
            samples,
            "en pixels fyra prover, i sextondels pixlar från övre vänstra hörnet (SPEC-D.7.2)",
        ),
        (
            "GLOSS_EXPONENT",
            format!("{} + {} · gloss", m3::GLOSS_EXPONENT.0, m3::GLOSS_EXPONENT.1),
            "blänkets exponent (SPEC-D.7.4)",
        ),
        (
            "SHADOW_MAP_SIDE",
            m3::SHADOW_MAP_SIDE.to_string(),
            "skuggkartans sida i texlar (SPEC-D.7.5)",
        ),
        (
            "SHADOW_OFFSET",
            format!("{}", m3::SHADOW_OFFSET),
            "punkten flyttas så många `shadow_r / SHADOW_MAP_SIDE` längs normalen (SPEC-D.7.5)",
        ),
        (
            "SHADOW_MARGIN_DIVISOR",
            format!("{}", m3::SHADOW_MARGIN_DIVISOR),
            "en texel skuggar en punkt som ligger mer än `shadow_reach` delat med talet bakom den (SPEC-D.7.5)",
        ),
        (
            "SHADOW_TAPS",
            format!("{0} × {0}", m3::SHADOW_TAPS),
            "texlarna kring punkten som skuggan är andelen av (SPEC-D.7.5)",
        ),
    ];
    for (name, value, means) in rules {
        let _ = writeln!(w, "| `{name}` | {value} | {means} |");
    }
    out
}

/// Where the listing of what ABI 1.4 adds lives.
pub const PATH_1_4: &str = "docs/ABI-1.4.md";

/// The human-readable listing of what ABI 1.4 adds, byte for byte what
/// `docs/ABI-1.4.md` holds (SPEC-G.1.1). ABI 1.4 is frozen (SPEC-G.1.2):
/// the file is pinned to its bytes (`spec_g_1_2_abi_1_4_listing_is_frozen`).
pub fn abi_1_4_listing() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.4 – tillägg till 1.3");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.4`; testet \\\n\
         `spec_g_1_2_abi_1_4_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.3.md` gäller oförändrat; det \\\n\
         här är det 1.4 lägger till. ABI 1.4 är fryst sedan v0.7.0 (SPEC-G.1.2). Normativ \\\n\
         text står i `SPEC.md` bilaga G; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.4 (`abi_version()` returnerar 104; `vy_init` får `abi_minor` 4)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_4.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.3 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 4).count();
    for (i, s) in vy_abi::IMPORTS_1_4.iter().enumerate() {
        let group = match s.name {
            "id_sign" => "identitet, capability `identity` (SPEC-G.2.2)",
            other => unreachable!("an import of 1.4 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Event-typer");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Typ | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in vy_abi::event::ADDED_1_4 {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Capability-id (`a` i `CAPABILITY`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Id | Capability |");
    let _ = writeln!(w, "| --- | --- |");
    for (id, name) in vy_abi::cap::ADDED_1_4 {
        let _ = writeln!(w, "| {id} | `{name}` |");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    use vy_abi::id;
    let rows: [(&str, String, &str); 5] = [
        (
            "frågans längd (`id_sign.len`)",
            format!("1–{} byte", id::MAX_CHALLENGE),
            "SPEC-G.2.2",
        ),
        (
            "begäranden som väntar på svar",
            "1".to_string(),
            "SPEC-G.2.2",
        ),
        (
            "begäranden per minut",
            format!("{}", id::MAX_REQUESTS_PER_MINUTE),
            "SPEC-G.2.2",
        ),
        (
            "tryckets fönster när klienten behöver fråga",
            format!("{} ms", vy_runtime::GESTURE_WINDOW_MS),
            "SPEC-G.2.2",
        ),
        (
            "intygets fyra första byte",
            format!("`{}`", String::from_utf8_lossy(&id::ASSERTION_MAGIC)),
            "SPEC-G.2.4",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.5 adds lives.
pub const PATH_1_5: &str = "docs/ABI-1.5.md";

/// The human-readable listing of what ABI 1.5 adds, byte for byte what
/// `docs/ABI-1.5.md` holds (SPEC-H.1.1). ABI 1.5 is frozen (SPEC-H.1.2):
/// the file is pinned to its bytes (`spec_h_1_2_abi_1_5_listing_is_frozen`).
pub fn abi_1_5_listing() -> String {
    use vy_abi::m3;
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.5 – tillägg till 1.4");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.5`; testet \\\n\
         `spec_h_1_2_abi_1_5_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.4.md` gäller oförändrat; det \\\n\
         här är det 1.5 lägger till. ABI 1.5 är fryst sedan v0.8.0 (SPEC-H.1.2). Normativ \\\n\
         text står i `SPEC.md` bilaga H; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.5 (`abi_version()` returnerar 105; `vy_init` får `abi_minor` 5)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_5.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.4 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 5).count();
    for (i, s) in vy_abi::IMPORTS_1_5.iter().enumerate() {
        let group = match s.name {
            "dl_look" => "3D-lagret i linjärt ljus (SPEC-H.2.2)",
            "dl_light" => "3D-lagret, punktljus (SPEC-H.2.3)",
            "dl_glass" => "3D-lagret, glas (SPEC-H.2.4)",
            other => unreachable!("an import of 1.5 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Opkoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in vy_abi::op::ADDED_1_5 {
        let _ = writeln!(
            w,
            "| 0x{:02X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows: [(&str, String, &str); 10] = [
        (
            "`LIGHT` i en lista",
            format!("högst {}", m3::MAX_LIGHTS),
            "SPEC-H.2.1",
        ),
        (
            "`MESH` och `GLASS` i en lista",
            format!("högst {} tillsammans", m3::MAX_MESHES),
            "SPEC-H.2.1",
        ),
        (
            "vad `dl_look`, `dl_light` och `dl_glass` läser",
            format!(
                "{}, {} och {} byte",
                m3::LOOK_ARG_BYTES,
                m3::LIGHT_ARG_BYTES,
                m3::GLASS_ARG_BYTES
            ),
            "SPEC-H.2.2–H.2.4",
        ),
        (
            "`dl_glass` läser",
            m3::GLASS_ARG_FIELDS.to_string(),
            "SPEC-H.2.4",
        ),
        (
            "`exposure`",
            format!("2^-20–{}", m3::EXPOSURE.1),
            "SPEC-H.2.2",
        ),
        (
            "`bloom`, `bloom_from`, `haze`",
            format!("0–1, 0–{}, 0–{}", m3::MAX_BLOOM_FROM, m3::MAX_HAZE),
            "SPEC-H.2.2",
        ),
        (
            "ljusets `reach`",
            format!("minst 2^{}", m3::MIN_REACH.log2() as i32),
            "SPEC-H.2.3",
        ),
        (
            "ljusets `color` och glasets `tint`, per kanal",
            format!("0–{}", m3::MAX_LIGHT_COLOUR),
            "SPEC-H.2.3, SPEC-H.2.4",
        ),
        (
            "`GLASS`:s `flags`",
            format!(
                "bit 0 olyst ({}), bit 1 adderande ({}), bit 2 tar emot skugga ({})",
                m3::UNLIT,
                m3::ADDITIVE,
                m3::RECEIVES
            ),
            "SPEC-H.2.5",
        ),
        (
            "glödens storlekar och vikter",
            format!(
                "{}, ({}) / 16",
                m3::BLOOM_LEVELS,
                m3::BLOOM_TAPS.map(|t| t.to_string()).join(", ")
            ),
            "SPEC-H.3.4",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.6 adds lives.
pub const PATH_1_6: &str = "docs/ABI-1.6.md";

/// The human-readable listing of what ABI 1.6 adds, byte for byte what
/// `docs/ABI-1.6.md` holds (SPEC-I.1.1). ABI 1.6 is frozen
/// (SPEC-I.1.2): the file is pinned to its bytes (`the_listings_of_v0_9_0_are_frozen`).
pub fn abi_1_6_listing() -> String {
    use vy_abi::m3;
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.6 – tillägg till 1.5");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.6`; testet \\\n\
         `spec_i_1_1_abi_1_6_listing` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.5.md` gäller oförändrat; det \\\n\
         här är det 1.6 lägger till. ABI 1.6 är fryst sedan v0.9.0 (SPEC-I.1.2). Normativ \\\n\
         text står i `SPEC.md` bilaga I; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.6 (`abi_version()` returnerar 106; `vy_init` får `abi_minor` 6)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_6.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.5 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 6).count();
    for (i, s) in vy_abi::IMPORTS_1_6.iter().enumerate() {
        let group = match s.name {
            "dl_shade" => "3D-lagret, hur ljuset faller (SPEC-I.2.2)",
            "dl_grade" => "3D-lagret, bildens färg (SPEC-I.2.3)",
            "dl_relief" => "3D-lagret, relief i en bild (SPEC-I.2.4)",
            other => unreachable!("an import of 1.6 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Opkoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in vy_abi::op::ADDED_1_6 {
        let _ = writeln!(
            w,
            "| 0x{:02X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    // Numbers as the appendix writes them: a decimal comma and a minus.
    let num = |v: f32| format!("{v}").replace('.', ",").replace('-', "−");
    let range = |r: (f32, f32)| format!("{}–{}", num(r.0), num(r.1));
    let rows: [(&str, String, &str); 9] = [
        (
            "`RELIEF` i en lista",
            format!("högst {}, en för varje bild", m3::MAX_RELIEFS),
            "SPEC-I.2.1",
        ),
        (
            "vad `dl_shade`, `dl_grade` och `dl_relief` läser",
            format!(
                "{}, {} och {} byte",
                m3::SHADE_ARG_BYTES,
                m3::GRADE_ARG_BYTES,
                m3::RELIEF_ARG_BYTES
            ),
            "SPEC-I.2.2–I.2.4",
        ),
        (
            "`dl_shade` läser",
            m3::SHADE_ARG_FIELDS.to_string(),
            "SPEC-I.2.2",
        ),
        (
            "`dl_relief` läser",
            m3::RELIEF_ARG_FIELDS.to_string(),
            "SPEC-I.2.4",
        ),
        (
            "`ao_radius`, `ao_strength`",
            format!(
                "2^{}–{}, 0–1",
                m3::AO_RADIUS.0.log2() as i32,
                m3::AO_RADIUS.1
            ),
            "SPEC-I.2.2",
        ),
        (
            "`soft`, `sharp`, `shafts`",
            format!(
                "0–{}, 1–{}, 0–{}",
                m3::MAX_SOFT,
                m3::MAX_SHARP,
                m3::MAX_SHAFTS
            ),
            "SPEC-I.2.2",
        ),
        (
            "`saturation`, `contrast`, `warmth`, `vignette`, `sharpen`",
            m3::GRADE_RANGES.map(range).join(", "),
            "SPEC-I.2.3",
        ),
        (
            "reliefens `depth`",
            format!(
                "2^{}–{}",
                m3::RELIEF_DEPTH.0.log2() as i32,
                m3::RELIEF_DEPTH.1
            ),
            "SPEC-I.2.4",
        ),
        (
            "skuggan i vrår och strålarna",
            format!(
                "{} punkter i {} vridningar ({}), {} steg",
                m3::AO_POINTS,
                m3::AO_TURNS.len(),
                m3::AO_TURNS.map(|t| t.to_string()).join(", "),
                m3::SHAFT_STEPS
            ),
            "SPEC-I.3.2, SPEC-I.3.7",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.7 adds lives.
pub const PATH_1_7: &str = "docs/ABI-1.7.md";

/// The human-readable listing of what ABI 1.7 adds, byte for byte what
/// `docs/ABI-1.7.md` holds (SPEC-J.1.1). ABI 1.7 is frozen
/// (SPEC-J.1.2): the file is pinned to its bytes (`the_listings_of_v0_9_0_are_frozen`).
pub fn abi_1_7_listing() -> String {
    use vy_abi::msg;
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.7 – tillägg till 1.6");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.7`; testet \\\n\
         `spec_j_1_1_abi_1_7_listing` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.6.md` gäller oförändrat; det \\\n\
         här är det 1.7 lägger till. ABI 1.7 är fryst sedan v0.9.0 (SPEC-J.1.2). Normativ \\\n\
         text står i `SPEC.md` bilaga J; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.7 (`abi_version()` returnerar 107; `vy_init` får `abi_minor` 7)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_7.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.6 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 7).count();
    for (i, s) in vy_abi::IMPORTS_1_7.iter().enumerate() {
        let group = match s.name {
            "msg_device" => "brev, enheten, capability `messaging` (SPEC-J.2.2)",
            "msg_seal" => "brev, försegla, capability `messaging` (SPEC-J.2.3)",
            "msg_open" => "brev, öppna, capability `messaging` (SPEC-J.2.4)",
            other => unreachable!("an import of 1.7 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Event-typer");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Typ | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in vy_abi::event::ADDED_1_7 {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Capability-id (`a` i `CAPABILITY`)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Id | Capability |");
    let _ = writeln!(w, "| --- | --- |");
    for (id, name) in vy_abi::cap::ADDED_1_7 {
        let _ = writeln!(w, "| {id} | `{name}` |");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows: [(&str, String, &str); 10] = [
        (
            "`msg_device`: åtgärden",
            format!(
                "1 byte: {} publicera, {} bevisa",
                msg::OP_PUBLISH,
                msg::OP_PROVE
            ),
            "SPEC-J.2.2",
        ),
        (
            "`msg_device`: frågan efter åtgärden",
            format!("1–{} byte", msg::MAX_CHALLENGE),
            "SPEC-J.2.2",
        ),
        (
            "`msg_seal`: mottagaren",
            format!(
                "{} och ett nyckelpaket med längden i 2 byte, eller {} och en session ({} byte)",
                msg::TO_BUNDLE,
                msg::TO_SESSION,
                msg::ID_LEN
            ),
            "SPEC-J.2.3",
        ),
        (
            "`msg_seal` och `msg_open`: nyttolastens art",
            format!(
                "1 byte: {} text, {} sidans data",
                msg::ART_TEXT,
                msg::ART_DATA
            ),
            "SPEC-J.2.3",
        ),
        (
            "`msg_seal`: texten, och allt `msg_seal` läser",
            format!("högst {} byte, högst {} byte", msg::MAX_TEXT, msg::MAX_SEAL),
            "SPEC-J.2.3",
        ),
        (
            "`msg_open`: kuvertet",
            format!("1–{} byte", msg::MAX_ENVELOPE),
            "SPEC-J.2.4",
        ),
        (
            "lägen i svaret från `msg_open`",
            format!(
                "{} skrivit till, {} förfrågan, {} ny nyckel eller enhet",
                msg::KNOWN,
                msg::NEW,
                msg::CHANGED
            ),
            "SPEC-J.2.4",
        ),
        (
            "begäranden som väntar på svar",
            format!("högst {}", msg::MAX_PENDING),
            "SPEC-J.2.6",
        ),
        (
            "begäranden per minut",
            format!("{}", msg::MAX_REQUESTS_PER_MINUTE),
            "SPEC-J.2.6",
        ),
        (
            "tryckets fönster när klienten behöver fråga",
            format!("{} ms", vy_runtime::GESTURE_WINDOW_MS),
            "SPEC-J.2.2, SPEC-J.2.3",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.8 adds lives.
pub const PATH_1_8: &str = "docs/ABI-1.8.md";

/// The human-readable listing of what ABI 1.8 adds, byte for byte what
/// `docs/ABI-1.8.md` holds (SPEC-K.1.1). ABI 1.8 is frozen
/// (SPEC-K.1.2): the file is pinned to its bytes (`the_listings_of_v0_9_0_are_frozen`).
pub fn abi_1_8_listing() -> String {
    use vy_abi::{msg, sealed};
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.8 – tillägg till 1.7");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.8`; testet \\\n\
         `spec_k_1_2_bilaga_k_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \\\n\
         avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.7.md` gäller \\\n\
         oförändrat; det här är det 1.8 lägger till. ABI 1.8 är fryst sedan v0.9.0 (SPEC-K.1.2). \\\n\
         Normativ text står i `SPEC.md` bilaga K; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.8 (`abi_version()` returnerar 108; `vy_init` får `abi_minor` 8)."
    );
    let _ = writeln!(
        w,
        "- Ingen ny capability: importerna gäller en förseglad sida, en med `messaging` {{sealed: true}} (SPEC-K.2.1, SPEC-8.2.7)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_8.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.7 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 8).count();
    for (i, s) in vy_abi::IMPORTS_1_8.iter().enumerate() {
        let group = match s.name {
            "msg_hold" => "förseglad text, ett brev som handtag (SPEC-K.2.3)",
            "msg_measure" => "förseglad text, höjden i en fast stil (SPEC-K.2.4)",
            "dl_letter" => "förseglad text, ett brev i listan (SPEC-K.2.5)",
            "sem_letter" => "förseglad text, brevet i klientens träd (SPEC-K.2.6)",
            "msg_talk" => "förseglad text, ett samtal (SPEC-K.2.7)",
            "dl_compose" => "förseglad text, klientens skrivruta (SPEC-K.2.8)",
            "dl_find" => "förseglad text, klientens sökruta (SPEC-K.2.9)",
            "msg_forward" => "förseglad text, vidarebefordra (SPEC-K.2.10)",
            "msg_copy" => "förseglad text, kopiera (SPEC-K.2.11)",
            "msg_drop" => "förseglad text, släppa ett handtag (SPEC-K.2.12)",
            other => unreachable!("an import of 1.8 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Event-typer");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Typ | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in vy_abi::event::ADDED_1_8 {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Opkoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in vy_abi::op::ADDED_1_8 {
        let _ = writeln!(
            w,
            "| 0x{:02X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let sizes = sealed::LOOK_SIZES.map(|s| format!("{s}"));
    let rows: [(&str, String, &str); 9] = [
        (
            "brev, samtal och text i en instans",
            format!(
                "högst {} brev, {} samtal och {} MiB",
                sealed::MAX_LETTERS,
                sealed::MAX_TALKS,
                sealed::MAX_TEXT_BYTES >> 20
            ),
            "SPEC-K.2.2",
        ),
        (
            "`msg_hold`: kuvertet",
            format!("1–{} byte", msg::MAX_ENVELOPE),
            "SPEC-K.2.3",
        ),
        (
            "de fasta stilarna (`look` 0–3)",
            format!(
                "rollen `ui`, vikten {}, {} logiska pixlar",
                sealed::LOOK_WEIGHT,
                sizes.join(", ")
            ),
            "SPEC-K.2.4",
        ),
        (
            "`msg_measure`: bredden",
            format!(
                "{}–{} logiska pixlar, avrundad nedåt till {}",
                sealed::MIN_WIDTH,
                sealed::MAX_WIDTH,
                sealed::WIDTH_STEP
            ),
            "SPEC-K.2.4",
        ),
        (
            "par av bredd och stil per brev",
            format!("högst {}", sealed::MAX_PAIRS),
            "SPEC-K.2.4",
        ),
        (
            "`dl_letter`: flaggor",
            format!("bit 0 ({}): användaren får markera", sealed::FLAG_SELECT),
            "SPEC-K.2.5, SPEC-K.4.3",
        ),
        (
            "`msg_talk`: mottagaren",
            format!("högst {} byte, som i `msg_seal`", sealed::MAX_TALK),
            "SPEC-K.2.7",
        ),
        (
            "`dl_compose` och `dl_find`: rutan",
            format!(
                "minst {} logiska pixlar åt varje håll; `max` 1–{} byte",
                sealed::MIN_BOX,
                msg::MAX_TEXT
            ),
            "SPEC-K.2.8, SPEC-K.2.9",
        ),
        (
            "begäranden",
            format!(
                "högst {} som väntar och {} i minuten, med bilaga J:s",
                msg::MAX_PENDING,
                msg::MAX_REQUESTS_PER_MINUTE
            ),
            "SPEC-K.2.14",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.9 adds lives.
pub const PATH_1_9: &str = "docs/ABI-1.9.md";

/// The human-readable listing of what ABI 1.9 adds, byte for byte what
/// `docs/ABI-1.9.md` holds (SPEC-L.1.1). ABI 1.9 is frozen
/// (SPEC-L.1.2): the file is pinned to its bytes (`the_listings_of_v0_9_0_are_frozen`).
pub fn abi_1_9_listing() -> String {
    use vy_abi::m3;
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.9 – tillägg till 1.8");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.9`; testet \\\n\
         `spec_l_1_2_bilaga_l_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \\\n\
         avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.8.md` gäller \\\n\
         oförändrat; det här är det 1.9 lägger till. ABI 1.9 är fryst sedan v0.9.0 (SPEC-L.1.2). \\\n\
         Normativ text står i `SPEC.md` bilaga L; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.9 (`abi_version()` returnerar 109; `vy_init` får `abi_minor` 9)."
    );
    let _ = writeln!(
        w,
        "- Ingen ny capability: hud och leder, gnistor och band, ritstil, skärpedjup, kantljus, \
         luft, vatten, många av samma och material i 3D-lagret, paketets egna filer och \
         handkontrollen (SPEC bilaga L)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_9.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.8 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 9).count();
    for (i, s) in vy_abi::IMPORTS_1_9.iter().enumerate() {
        let group = match s.name {
            "m3_skin" => "3D-lagret, en modell med hud (SPEC-L.2.1)",
            "dl_bend" => "3D-lagret, en modell böjd av sina leder (SPEC-L.2.2)",
            "dl_sparks" => "3D-lagret, gnistor vända mot ögat (SPEC-L.4.1)",
            "dl_trail" => "3D-lagret, ett band vänt mot ögat (SPEC-L.4.2)",
            "dl_toon" => "3D-lagret ritat tecknat, i toner med tuschlinjer (SPEC-L.6.2)",
            "dl_focus" => {
                "3D-lagret skarpt på ett avstånd och mjukt framför och bakom (SPEC-L.8.2)"
            }
            "dl_rim" => "3D-lagret, kantljus i motljus på en bilds ytor (SPEC-L.10.2)",
            "dl_air" => "3D-lagret, dimman och diset tunnare med höjden (SPEC-L.12.2)",
            "dl_water" => "3D-lagret, en modell ritad som vatten med vågor (SPEC-L.14.2)",
            "dl_many" => "3D-lagret, en modell ritad många gånger (SPEC-L.16.2)",
            "dl_matter" => "3D-lagret, en bilds karta för glans och sken (SPEC-L.18.2)",
            "dl_cut" => "3D-lagret, hål i en bilds ytor där alfan är under en kant (SPEC-L.20.2)",
            "dl_mirror" => "3D-lagret, vattnet speglar det som står över det (SPEC-L.22.2)",
            "dl_far" => "3D-lagret, en andra skuggkarta där den första inte når (SPEC-L.24.2)",
            "dl_sheer" => "3D-lagret, solen genom en bilds ytor bakifrån (SPEC-L.26.2)",
            "dl_wind" => "3D-lagret, vinden flyttar en bilds hörn efter deras höjd (SPEC-L.28.2)",
            "dl_clouds" => "3D-lagret, en bild över solens ljus, molnens skuggor (SPEC-L.30.2)",
            "res_read" => "paketets egna rådatafiler (SPEC-L.32.1)",
            "dl_picture" => "display list, en del av en bild filtrerad och färgad (SPEC-L.34.1)",
            other => unreachable!("an import of 1.9 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Event-typer");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Typ | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in vy_abi::event::ADDED_1_9 {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "### Handkontrollens knappar (`a` i `PAD`, SPEC-L.33.1)");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Bit | Knapp |");
    let _ = writeln!(w, "| --- | --- |");
    for (i, (_, name)) in vy_abi::pad::NAMES.iter().enumerate() {
        let _ = writeln!(w, "| {i} | {name} |");
    }
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "En spak och paret avtryckare är två 16-bitarstal i ett: det första i de lägre bitarna. \
         Spakarna går från −{0} till {0}, avtryckarna från 0 till {0}.",
        vy_abi::pad::FULL
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Opkoder");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Op | Namn | Fält | Byte |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for o in vy_abi::op::ADDED_1_9 {
        let _ = writeln!(
            w,
            "| 0x{:02X} | `{}` | {} | {} |",
            o.code, o.name, o.fields, o.bytes
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows: [(&str, String, &str); 24] = [
        (
            "`m3_skin`: ett hörn",
            format!("{} byte: {}", m3::SKIN_VERTEX_BYTES, m3::SKIN_VERTEX_FIELDS),
            "SPEC-L.2.1",
        ),
        (
            "`m3_skin`: `len`",
            format!("{}–{} byte", m3::SKIN_HEADER_BYTES, m3::MAX_SKIN_BYTES),
            "SPEC-L.2.1",
        ),
        (
            "leder i en modell och en `BEND`",
            format!(
                "1–{}; ett hörns fyra vikter summerar till {}",
                m3::MAX_JOINTS,
                m3::WEIGHT_SUM
            ),
            "SPEC-L.2.1, SPEC-L.2.2",
        ),
        (
            "`dl_bend`: det den läser",
            format!(
                "{} byte och {} per led: {}",
                m3::MESH_ARG_BYTES,
                m3::JOINT_BYTES,
                m3::BEND_ARG_FIELDS
            ),
            "SPEC-L.2.2",
        ),
        (
            "`BEND` i en lista",
            format!(
                "högst {} med sammanlagt högst {} leder; var och en räknas som en `MESH`",
                m3::MAX_BENDS,
                m3::MAX_LIST_JOINTS
            ),
            "SPEC-L.2.3",
        ),
        (
            "`dl_sparks`: det den läser",
            format!(
                "{} byte ({}) och {} per gnista: {}",
                m3::SPARKS_HEADER_BYTES,
                m3::SPARKS_ARG_FIELDS,
                m3::SPARK_BYTES,
                m3::SPARK_FIELDS
            ),
            "SPEC-L.4.1",
        ),
        (
            "`dl_trail`: det den läser",
            format!(
                "{} byte ({}) och {} per punkt: {}",
                m3::TRAIL_HEADER_BYTES,
                m3::TRAIL_ARG_FIELDS,
                m3::TRAIL_POINT_BYTES,
                m3::TRAIL_POINT_FIELDS
            ),
            "SPEC-L.4.2",
        ),
        (
            "gnistor och punkter",
            format!(
                "1–{} gnistor i en `SPARKS`, i ett rutnät om 1–{} rutor per sida; {}–{} punkter i \
                 en `TRAIL`",
                m3::MAX_SPARKS,
                m3::MAX_CELLS,
                m3::TRAIL_POINTS.0,
                m3::TRAIL_POINTS.1
            ),
            "SPEC-L.4.1, SPEC-L.4.2",
        ),
        (
            "`SPARKS` och `TRAIL` i en lista",
            format!(
                "högst {} gnistor; var och en räknas som en `MESH` med 2 trianglar och 4 hörn per \
                 gnista och 2 · (count − 1) trianglar och 2 · count hörn per band",
                m3::MAX_LIST_SPARKS
            ),
            "SPEC-L.4.3",
        ),
        (
            "`dl_toon`: det den läser",
            format!(
                "{} byte: {}; `bands` 0–{}, `soft` 0–0,25, `shadow` 0–2, `flat` 0–1, `ink` 0–4, `ink_rgb` 0–1, \
                 `edge` 0,001–1, `crease` 0–180; högst en `TOON` i en lista, efter dess `LOOK`",
                m3::TOON_ARG_BYTES,
                m3::TOON_ARG_FIELDS,
                m3::MAX_BANDS
            ),
            "SPEC-L.6.1, SPEC-L.6.2",
        ),
        (
            "`dl_focus`: det den läser",
            format!(
                "{} byte: {}; `distance` och `sharp` 0–1000000, `range` 0,001–1000000, `blur` 0–1, `size` {}–{}; \
                 högst en `FOCUS` i en lista, efter dess `LOOK` och `TOON`",
                m3::FOCUS_ARG_BYTES,
                m3::FOCUS_ARG_FIELDS,
                m3::FOCUS_SIZES.0,
                m3::FOCUS_SIZES.1
            ),
            "SPEC-L.8.1, SPEC-L.8.2",
        ),
        (
            "`dl_rim`: det den läser",
            format!(
                "{} byte: {}; `strength` 0–16, `width` 0,01–1; högst {} `RIM` i en lista, en för varje bild, efter dess `LOOK`",
                m3::RIM_ARG_BYTES,
                m3::RIM_ARG_FIELDS,
                m3::MAX_RIMS
            ),
            "SPEC-L.10.1, SPEC-L.10.2",
        ),
        (
            "`dl_air`: det den läser",
            format!(
                "{} byte: {}; `base` ±1048576, `falloff` 0,001–1048576; högst en `AIR` i en lista, efter dess `LOOK`",
                m3::AIR_ARG_BYTES,
                m3::AIR_ARG_FIELDS
            ),
            "SPEC-L.12.1, SPEC-L.12.2",
        ),
        (
            "`dl_water`: det den läser",
            format!(
                "{} byte: {}; `m` och `time` ±1048576, `colour` 0–4, `angle` ±1000, `length` 0,01–100000, `height` \
                 0–1000, `speed` ±100000; högst {} `WATER` i en lista, efter dess `LOOK` och `BEND`, var och en \
                 räknad som en `MESH`",
                m3::WATER_ARG_BYTES,
                m3::WATER_ARG_FIELDS,
                m3::MAX_WATERS
            ),
            "SPEC-L.14.1, SPEC-L.14.2",
        ),
        (
            "`dl_many`: det den läser",
            format!(
                "12 + {} · count byte: {}; count 1–{}, högst {} instanser i en lista, var och en \
                 räknad med modellens trianglar och hörn; `flags` som `dl_mesh`, och {} `utan linjer`",
                m3::INSTANCE_BYTES,
                m3::MANY_ARG_FIELDS,
                m3::MAX_INSTANCES,
                m3::MAX_LIST_INSTANCES,
                m3::UNLINED
            ),
            "SPEC-L.16.1, SPEC-L.16.2, SPEC-L.17.2",
        ),
        (
            "`dl_matter`: det den läser",
            format!(
                "{} byte: {}; `glow` 0–{}; högst {} `MATTER` i en lista, en för varje bild, efter dess `LOOK`",
                m3::MATTER_ARG_BYTES,
                m3::MATTER_ARG_FIELDS,
                m3::MAX_GLOW,
                m3::MAX_MATTERS
            ),
            "SPEC-L.18.1, SPEC-L.18.2",
        ),
        (
            "`dl_cut`: det den tar",
            format!(
                "bildens nummer och `edge` {}–{}, inget minne; högst {} `CUT` i en lista, en för \
                 varje bild, utan krav på `LOOK`",
                m3::CUT_EDGE.0,
                m3::CUT_EDGE.1,
                m3::MAX_CUTS
            ),
            "SPEC-L.20.1, SPEC-L.20.2",
        ),
        (
            "`dl_mirror`: det den tar",
            format!(
                "planets `height`, belopp högst {}, och `ripple` 0–{}, inget minne; högst en \
                 `MIRROR` i en lista, efter dess `LOOK`",
                m3::MAX_MIRROR_HEIGHT,
                m3::MAX_RIPPLE
            ),
            "SPEC-L.22.1, SPEC-L.22.2",
        ),
        (
            "`dl_far`: det den tar",
            "kartans mitt, `radius` och `reach`, belopp högst 2^20 och `radius` och `reach` minst \
             2^-20, inget minne; högst en `FAR` i en lista"
                .to_string(),
            "SPEC-L.24.1, SPEC-L.24.2",
        ),
        (
            "`dl_sheer`: det den tar",
            format!(
                "bildens nummer och `amount` 0–{}, inget minne; högst {} `SHEER` i en lista, en \
                 för varje bild, efter dess `LOOK`",
                m3::MAX_SHEER,
                m3::MAX_SHEERS
            ),
            "SPEC-L.26.1, SPEC-L.26.2",
        ),
        (
            "`dl_wind`: det den tar",
            format!(
                "bildens nummer, `x` och `z` −{w}–{w} och `phase` 0–{}, inget minne; högst {} `WIND` \
                 i en lista, en för varje bild, utan krav på `LOOK`",
                m3::MAX_PHASE,
                m3::MAX_WINDS,
                w = m3::MAX_WIND,
            ),
            "SPEC-L.28.1, SPEC-L.28.2",
        ),
        (
            "`dl_clouds`: det den tar",
            format!(
                "bildens nummer, `scale` {}–{}, `x`, `z` och `strength` 0–1, inget minne; högst en \
                 `CLOUDS` i en lista, utan krav på `LOOK`",
                m3::CLOUD_SCALE.0,
                m3::CLOUD_SCALE.1,
            ),
            "SPEC-L.30.1, SPEC-L.30.2",
        ),
        (
            "`res_read`: det den ger",
            "högst `max` byte ur resursen `id` från byte `at`, eller hur mycket som är kvar med \
             `max` 0; bara rådata, `application/octet-stream`"
                .to_string(),
            "SPEC-L.32.1, SPEC-L.32.2",
        ),
        (
            "`dl_picture`: det den tar",
            "det `dl_sprite` tar med en färg `0xRRGGBBAA` i stället för `flags`; filtret når högst \
             4 källpixlar från målpixelns mitt"
                .to_string(),
            "SPEC-L.34.2, SPEC-L.35.2, SPEC-L.35.4",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.10 adds is kept.
pub const PATH_1_10: &str = "docs/ABI-1.10.md";

/// The human-readable listing of what ABI 1.10 adds, byte for byte what
/// `docs/ABI-1.10.md` holds (SPEC-M.1.1). ABI 1.10 is frozen
/// (SPEC-M.1.2): the file is pinned to its bytes (`the_listings_of_v0_9_0_are_frozen`).
pub fn abi_1_10_listing() -> String {
    use vy_abi::scene;
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.10 – tillägg till 1.9");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.10`; testet \\\n\
         `spec_m_1_2_bilaga_m_is_frozen_with_its_first_release` i `vy-cli` fallerar när filen \\\n\
         avviker från konstanterna. Allt i `docs/ABI-1.0.md` till `docs/ABI-1.9.md` gäller \\\n\
         oförändrat; det här är det 1.10 lägger till. ABI 1.10 är fryst sedan v0.9.0 (SPEC-M.1.2). \\\n\
         Normativ text står i `SPEC.md` bilaga M; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.10 (`abi_version()` returnerar 110; `vy_init` får `abi_minor` 10)."
    );
    let _ = writeln!(
        w,
        "- Ingen ny capability, händelse eller opkod: ljud ur paketet och en ljudlista med \
         plats, slingor och eko (SPEC bilaga M)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_10.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    // The imports of 1.0 to 1.9 come before: numbered on from them.
    let before = vy_abi::imports().filter(|(_, minor)| *minor < 10).count();
    for (i, s) in vy_abi::IMPORTS_1_10.iter().enumerate() {
        let group = match s.name {
            "snd_open" => "ljud ur en QOA-fil i paketet (SPEC-M.2.1)",
            "snd_scene" => "ljudlistan: lyssnaren, ekot och rösterna (SPEC-M.3.1)",
            "res_ready" => "om en av paketets filer har kommit (SPEC-M.4.1)",
            other => unreachable!("an import of 1.10 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let rows = [
        (
            "`snd_scene`: det den läser",
            format!(
                "{} byte och {} per röst; fälten och deras värden står i tabellerna i M.3",
                scene::HEAD_BYTES,
                scene::VOICE_BYTES
            ),
            "SPEC-M.3.1",
        ),
        (
            "röster i en lista",
            format!(
                "0–{}; högst {} hörs samtidigt",
                scene::MAX_VOICES,
                scene::MAX_HEARD
            ),
            "SPEC-M.3.2, SPEC-M.3.7",
        ),
        (
            "listor mellan två frames",
            format!("{}", scene::MAX_SCENES_PER_FRAME),
            "SPEC-M.3.2",
        ),
        (
            "en slinga",
            format!("minst {} prover", scene::MIN_LOOP),
            "SPEC-M.3.1",
        ),
        (
            "ekots längd",
            format!("0–{} ms", scene::MAX_DECAY),
            "SPEC-M.3.1",
        ),
        (
            "platser, riktningar och avstånd",
            format!(
                "belopp högst {}; `near` minst {}",
                scene::MOST,
                scene::LEAST_NEAR
            ),
            "SPEC-M.3.1",
        ),
        (
            "levande ljud, med dem ur paketet",
            format!("{}", vy_abi::snd::MAX_SOUNDS),
            "SPEC-M.2.2",
        ),
    ];
    for (what, value, rule) in rows {
        let _ = writeln!(w, "| {what} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.3 adds lives.
pub const PATH_1_3: &str = "docs/ABI-1.3.md";

/// The human-readable listing of what ABI 1.3 adds, byte for byte what
/// `docs/ABI-1.3.md` holds (SPEC-F.1.1). ABI 1.3 is frozen (SPEC-F.1.2):
/// the file is pinned to its bytes (`spec_f_1_2_abi_1_3_listing_is_frozen`).
pub fn abi_1_3_listing() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.3 – tillägg till 1.2");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.3`; testet \\\n\
         `spec_f_1_2_abi_1_3_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md`, `docs/ABI-1.1.md` och `docs/ABI-1.2.md` gäller \\\n\
         oförändrat; det här är det 1.3 lägger till. ABI 1.3 är fryst sedan v0.6.0 \\\n\
         (SPEC-F.1.2). Normativ text står i `SPEC.md` bilaga F; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.3 (`abi_version()` returnerar 103; `vy_init` får `abi_minor` 3)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_3.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    let before = vy_abi::IMPORTS.len() + vy_abi::IMPORTS_1_1.len() + vy_abi::IMPORTS_1_2.len();
    for (i, s) in vy_abi::IMPORTS_1_3.iter().enumerate() {
        let group = match s.name {
            "snd_sample" | "snd_drop" | "snd_play" => "ljud (SPEC-F.2.1)",
            other => unreachable!("an import of 1.3 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            before + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Gräns | Värde | Regel |");
    let _ = writeln!(w, "| --- | --- | --- |");
    use vy_abi::snd;
    let rows: [(&str, String, &str); 8] = [
        (
            "ett ljuds längd",
            format!("2–{} byte, jämnt antal", snd::MAX_SOUND_BYTES),
            "SPEC-F.2.2",
        ),
        (
            "ett ljuds takt",
            format!("{}–{} prover/s", snd::MIN_RATE, snd::MAX_RATE),
            "SPEC-F.2.2",
        ),
        (
            "levande ljud per instans",
            format!("{}", snd::MAX_SOUNDS),
            "SPEC-F.2.2",
        ),
        (
            "ljudens längd tillsammans",
            format!("{} byte", snd::MAX_TOTAL_BYTES),
            "SPEC-F.2.2",
        ),
        (
            "`snd_play.left`, `snd_play.right`",
            format!("0–{} tusendelar", snd::MAX_GAIN),
            "SPEC-F.2.4",
        ),
        (
            "`snd_play.pitch`",
            format!("{}–{} tusendelar", snd::MIN_PITCH, snd::MAX_PITCH),
            "SPEC-F.2.4",
        ),
        (
            "spelningar per frame",
            format!("{}", snd::MAX_PLAYS_PER_FRAME),
            "SPEC-F.2.4",
        ),
        (
            "spelningar som ljuder samtidigt",
            format!("{}", snd::MAX_VOICES),
            "SPEC-F.2.6",
        ),
    ];
    for (name, value, rule) in rows {
        let _ = writeln!(w, "| {name} | {value} | {rule} |");
    }
    out
}

/// Where the listing of what ABI 1.2 adds lives.
pub const PATH_1_2: &str = "docs/ABI-1.2.md";

/// The human-readable listing of what ABI 1.2 adds, byte for byte what
/// `docs/ABI-1.2.md` holds (SPEC-E.1.1). Frozen since v0.5.0
/// (SPEC-E.1.2): the file is pinned to its digest as the 1.0 and 1.1
/// listings are (`tests::spec_e_1_2_abi_1_2_listing_is_frozen`).
pub fn abi_1_2_listing() -> String {
    let mut out = String::new();
    let w = &mut out;
    let _ = writeln!(w, "# Vy ABI 1.2 – tillägg till 1.1");
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "Genererad ur `crates/vy-abi` av `vy-cli abi-dump 1.2`; testet \\\n\
         `spec_e_1_2_abi_1_2_listing_is_frozen` i `vy-cli` fallerar när filen avviker från \\\n\
         konstanterna. Allt i `docs/ABI-1.0.md` och `docs/ABI-1.1.md` gäller oförändrat; det här \\\n\
         är det 1.2 lägger till, och varje signatur, nummer och värde här ändras aldrig inom 1.x \\\n\
         (SPEC-E.1.2). Normativ text står i `SPEC.md` bilaga E; detta är registret."
    );
    let _ = writeln!(w);
    let _ = writeln!(
        w,
        "- ABI-version: 1.2 (`abi_version()` returnerar 102; `vy_init` får `abi_minor` 2)."
    );
    let _ = writeln!(w);
    let _ = writeln!(w, "## Importer ({})", vy_abi::IMPORTS_1_2.len());
    let _ = writeln!(w);
    let _ = writeln!(w, "| Nr | Funktion | Wasm-typ | Grupp |");
    let _ = writeln!(w, "| --- | --- | --- | --- |");
    for (i, s) in vy_abi::IMPORTS_1_2.iter().enumerate() {
        let group = match s.name {
            "pointer_lock" => "muslåsning (SPEC-E.2.1)",
            other => unreachable!("an import of 1.2 without a group: {other}"),
        };
        let _ = writeln!(
            w,
            "| {} | {} | `{}` | {group} |",
            vy_abi::IMPORTS.len() + vy_abi::IMPORTS_1_1.len() + i + 1,
            signature(s),
            wasm_types(s)
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Event-typer");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Typ | Namn | a | b | c | d |");
    let _ = writeln!(w, "| --- | --- | --- | --- | --- | --- |");
    for k in vy_abi::event::ADDED_1_2 {
        let _ = writeln!(
            w,
            "| {} | `{}` | {} | {} | {} | {} |",
            k.kind, k.name, k.args[0], k.args[1], k.args[2], k.args[3]
        );
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Argumentvärden");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Argument | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let _ = writeln!(w, "| `pointer_lock.on` | 1 | be om lås (SPEC-E.2.1) |");
    let _ = writeln!(w, "| `pointer_lock.on` | 0 | släpp låset (SPEC-E.2.2) |");
    for (v, means) in vy_abi::lock::NAMES {
        let id = if v == vy_abi::lock::BY_USER || v == vy_abi::lock::BY_CLIENT {
            "SPEC-E.2.4"
        } else {
            "SPEC-E.2.2"
        };
        let _ = writeln!(w, "| `POINTER_LOCK.b` | {v} | {means} ({id}) |");
    }
    let _ = writeln!(w);
    let _ = writeln!(w, "## Gränser");
    let _ = writeln!(w);
    let _ = writeln!(w, "| Konstant | Värde | Betydelse |");
    let _ = writeln!(w, "| --- | --- | --- |");
    let _ = writeln!(
        w,
        "| tryckets fönster | {} ms | ett `POINTER_DOWN`, eller ett `KEY_DOWN` som inte är en upprepning, så här nära ger lås (SPEC-E.2.1) |",
        vy_runtime::GESTURE_WINDOW_MS
    );
    let _ = writeln!(
        w,
        "| `POINTER_DELTA` per frame | 1 | summan av rörelsen, omedelbart före nästa `vy_frame` (SPEC-E.2.3) |"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    /// SPEC-E.1.1: the committed listing of what 1.2 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.2` prints
    /// it), with import 38, kinds 11 and 12 and the reasons of a release;
    /// the file is frozen and is not written anew (SPEC-E.1.2). The 1.0
    /// and 1.1 listings do not mention any of it.
    #[test]
    fn spec_e_1_1_abi_1_2_listing() {
        let listing = abi_1_2_listing();
        assert!(listing.contains("`abi_version()` returnerar 102"));
        assert!(listing.contains(
            "| 38 | `pointer_lock(on: i32) -> i32` | `(i32) -> i32` | muslåsning (SPEC-E.2.1) |"
        ));
        assert!(listing
            .contains("| 11 | `POINTER_LOCK` | 1 låst / 0 släppt | varför den släpptes | - | - |"));
        assert!(listing
            .contains("| 12 | `POINTER_DELTA` | dx × 100 | dy × 100 | knappar | modifierare |"));
        assert!(listing
            .contains("| `POINTER_LOCK.b` | 1 | användaren släppte det med Escape (SPEC-E.2.4) |"));
        assert!(listing.contains("| tryckets fönster | 1000 ms |"));
        for old in [abi_listing(), abi_1_1_listing()] {
            assert!(!old.contains("pointer_lock") && !old.contains("POINTER_LOCK"));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_2);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_2} differs from what vy-abi generates. The listing is frozen \
             (SPEC-E.1.2): what is wrong is the change to vy-abi, not the file. `cargo run -p \
             vy-cli -- abi-dump 1.2` prints what vy-abi gives now"
        );
    }

    /// SPEC-G.1.1: the committed listing of what 1.4 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.4` prints
    /// it), and nothing of it is in a listing of an earlier version.
    #[test]
    fn spec_g_1_1_abi_1_4_listing() {
        let listing = abi_1_4_listing();
        assert!(listing.contains("`abi_version()` returnerar 104"));
        for row in [
            "| 42 | `id_sign(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | identitet, capability `identity` (SPEC-G.2.2) |",
            "| 21 | `ID_SIGNED` | begärans id | 0, eller en felkod | ptr | len |",
            "| 7 | `identity` |",
            "| frågans längd (`id_sign.len`) | 1–1024 byte | SPEC-G.2.2 |",
            "| begäranden per minut | 30 | SPEC-G.2.2 |",
            "| tryckets fönster när klienten behöver fråga | 1000 ms | SPEC-G.2.2 |",
            "| intygets fyra första byte | `VYA1` | SPEC-G.2.4 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_2_listing(),
            abi_1_3_listing(),
        ] {
            assert!(!old.contains("id_sign") && !old.contains("ID_SIGNED"));
            assert!(!old.contains("identity"));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_4);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_4} differs from what vy-abi generates: ABI 1.4 is frozen (SPEC-G.1.2)"
        );
    }

    /// SPEC-H.1.1: the committed listing of what 1.5 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.5` prints
    /// it), and nothing of it is in a listing of an earlier version.
    #[test]
    fn spec_h_1_1_abi_1_5_listing() {
        let listing = abi_1_5_listing();
        assert!(listing.contains("`abi_version()` returnerar 105"));
        for row in [
            "| 43 | `dl_look(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret i linjärt ljus (SPEC-H.2.2) |",
            "| 44 | `dl_light(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, punktljus (SPEC-H.2.3) |",
            "| 45 | `dl_glass(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, glas (SPEC-H.2.4) |",
            "| 0x0C | `LOOK` | exposure, bloom, bloom_from, haze: f32 | 17 |",
            "| 0x0D | `LIGHT` | at[3], color[3], reach: f32 | 29 |",
            "| 0x0E | `GLASS` | model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32; flags: u8 | 76 |",
            "| `LIGHT` i en lista | högst 16 | SPEC-H.2.1 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_2_listing(),
            abi_1_3_listing(),
            abi_1_4_listing(),
        ] {
            for name in ["dl_look", "dl_light", "dl_glass", "LOOK", "LIGHT", "GLASS"] {
                assert!(!old.contains(name), "{name}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_5);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_5} differs from what vy-abi generates: ABI 1.5 is frozen (SPEC-H.1.2)"
        );
    }

    /// SPEC-I.1.1: the committed listing of what 1.6 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.6` prints
    /// it), and nothing of it is in a listing of an earlier version.
    #[test]
    fn spec_i_1_1_abi_1_6_listing() {
        let listing = abi_1_6_listing();
        assert!(listing.contains("`abi_version()` returnerar 106"));
        for row in [
            "| 46 | `dl_shade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, hur ljuset faller (SPEC-I.2.2) |",
            "| 47 | `dl_grade(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, bildens färg (SPEC-I.2.3) |",
            "| 48 | `dl_relief(ptr: i32) -> i32` | `(i32) -> i32` | 3D-lagret, relief i en bild (SPEC-I.2.4) |",
            "| 0x0F | `SHADE` | ao_radius, ao_strength: f32; soft, sharp: u8; shafts: f32 | 15 |",
            "| 0x10 | `GRADE` | saturation, contrast, warmth, vignette, sharpen: f32 | 21 |",
            "| 0x11 | `RELIEF` | image: u16; depth: f32 | 7 |",
            "| `RELIEF` i en lista | högst 64, en för varje bild | SPEC-I.2.1 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_2_listing(),
            abi_1_3_listing(),
            abi_1_4_listing(),
            abi_1_5_listing(),
        ] {
            for name in [
                "dl_shade",
                "dl_grade",
                "dl_relief",
                "SHADE",
                "GRADE",
                "RELIEF",
            ] {
                assert!(!old.contains(name), "{name}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_6);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_6} differs from what vy-abi generates: run `cargo run -p vy-cli -- \
             abi-dump 1.6 > {PATH_1_6}` (ABI 1.6 is frozen, SPEC-I.1.2)"
        );
    }

    /// SPEC-J.1.1: the committed listing of what 1.7 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.7` prints
    /// it), and nothing of it is in a listing of an earlier version.
    #[test]
    fn spec_j_1_1_abi_1_7_listing() {
        let listing = abi_1_7_listing();
        assert!(listing.contains("`abi_version()` returnerar 107"));
        for row in [
            "| 49 | `msg_device(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, enheten, capability `messaging` (SPEC-J.2.2) |",
            "| 50 | `msg_seal(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, försegla, capability `messaging` (SPEC-J.2.3) |",
            "| 51 | `msg_open(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | brev, öppna, capability `messaging` (SPEC-J.2.4) |",
            "| 8 | `messaging` |",
            "| `msg_open`: kuvertet | 1–40960 byte | SPEC-J.2.4 |",
            "| `msg_seal` och `msg_open`: nyttolastens art | 1 byte: 0 text, 1 sidans data | SPEC-J.2.3 |",
            "| begäranden som väntar på svar | högst 16 | SPEC-J.2.6 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        assert!(listing.contains("| 22 | `MSG_DONE` |"), "{listing}");
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_2_listing(),
            abi_1_3_listing(),
            abi_1_4_listing(),
            abi_1_5_listing(),
            abi_1_6_listing(),
        ] {
            for name in [
                "msg_device",
                "msg_seal",
                "msg_open",
                "MSG_DONE",
                "messaging",
            ] {
                assert!(!old.contains(name), "{name}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_7);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_7} differs from what vy-abi generates: run `cargo run -p vy-cli -- \
             abi-dump 1.7 > {PATH_1_7}` (ABI 1.7 is frozen, SPEC-J.1.2)"
        );
    }

    /// SPEC-K.1.1, SPEC-K.1.2: the committed listing of what 1.8 adds is
    /// exactly what `vy-abi` generates (`cargo run -p vy-cli -- abi-dump
    /// 1.8` prints it), and nothing of it is in a listing of an earlier
    /// version. ABI 1.8 is frozen: the listing is pinned to its bytes
    /// (`the_listings_of_v0_9_0_are_frozen`).
    #[test]
    fn spec_k_1_2_bilaga_k_is_frozen_with_its_first_release() {
        let listing = abi_1_8_listing();
        assert!(listing.contains("`abi_version()` returnerar 108"));
        for row in [
            "| 52 | `msg_hold(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | förseglad text, ett brev som handtag (SPEC-K.2.3) |",
            "| 61 | `msg_drop(handle: i32) -> i32` | `(i32) -> i32` | förseglad text, släppa ett handtag (SPEC-K.2.12) |",
            "| 23 | `MSG_SIZE` |",
            "| 0x12 | `LETTER` | x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8 | 27 |",
            "| par av bredd och stil per brev | högst 4 | SPEC-K.2.4 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_2_listing(),
            abi_1_3_listing(),
            abi_1_4_listing(),
            abi_1_5_listing(),
            abi_1_6_listing(),
            abi_1_7_listing(),
        ] {
            for name in ["msg_hold", "dl_letter", "MSG_SIZE", "`LETTER`", "`COMPOSE`"] {
                assert!(!old.contains(name), "{name}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_8);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_8} differs from what vy-abi generates: run `cargo run -p vy-cli -- \
             abi-dump 1.8 > {PATH_1_8}` (ABI 1.8 is frozen, SPEC-K.1.2)"
        );
        let spec = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SPEC.md"))
            .unwrap();
        assert!(spec.contains("ABI 1.8 fryst sedan v0.9.0 (SPEC-K.1.2"));
    }

    /// SPEC-M.1.2: ABI 1.10 is frozen with the first client released with
    /// it. Until then `docs/ABI-1.10.md` is what the constants say, and
    /// no earlier listing has any of it.
    #[test]
    fn spec_m_1_2_bilaga_m_is_frozen_with_its_first_release() {
        let listing = abi_1_10_listing();
        for row in [
            "`abi_version()` returnerar 110",
            "| 81 | `snd_open(id: i32) -> i32` | `(i32) -> i32` | ljud ur en QOA-fil i paketet (SPEC-M.2.1) |",
            "| 82 | `snd_scene(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` |",
            "| 83 | `res_ready(id: i32) -> i32` | `(i32) -> i32` | om en av paketets filer har kommit (SPEC-M.4.1) |",
            "| röster i en lista | 0–256; högst 64 hörs samtidigt |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [abi_listing(), abi_1_8_listing(), abi_1_9_listing()] {
            for new in ["snd_open", "snd_scene", "res_ready"] {
                assert!(!old.contains(new), "{new}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_10);
        assert_eq!(
            std::fs::read_to_string(path).unwrap(),
            listing,
            "vy-cli abi-dump 1.10 > {PATH_1_10}"
        );
    }

    /// SPEC-L.1.1, SPEC-L.1.2: the committed listing of what ABI 1.9
    /// adds is exactly what `vy-abi` generates (`cargo run -p vy-cli --
    /// abi-dump 1.9` prints it), and nothing of it is in a listing of an
    /// earlier version. ABI 1.9 is frozen: the listing is pinned to its bytes
    /// (`the_listings_of_v0_9_0_are_frozen`).
    #[test]
    fn spec_l_1_2_bilaga_l_is_frozen_with_its_first_release() {
        let listing = abi_1_9_listing();
        assert!(listing.contains("`abi_version()` returnerar 109"));
        for row in [
            "| 62 | `m3_skin(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, en modell med hud (SPEC-L.2.1) |",
            "| 63 | `dl_bend(model: i32, ptr: i32, joints: i32) -> i32` | `(i32, i32, i32) -> i32` | 3D-lagret, en modell böjd av sina leder (SPEC-L.2.2) |",
            "| 0x15 | `BEND` |",
            "| `BEND` i en lista | högst 1024 med sammanlagt högst 65536 leder; var och en räknas som en `MESH` | SPEC-L.2.3 |",
            "| 64 | `dl_sparks(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, gnistor vända mot ögat (SPEC-L.4.1) |",
            "| 65 | `dl_trail(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 3D-lagret, ett band vänt mot ögat (SPEC-L.4.2) |",
            "| 0x16 | `SPARKS` |",
            "| 0x17 | `TRAIL` |",
            "| `SPARKS` och `TRAIL` i en lista | högst 65536 gnistor;",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [
            abi_listing(),
            abi_1_1_listing(),
            abi_1_5_listing(),
            abi_1_6_listing(),
            abi_1_8_listing(),
        ] {
            for name in [
                "m3_skin",
                "dl_bend",
                "`BEND`",
                "dl_sparks",
                "dl_trail",
                "`SPARKS`",
                "`TRAIL`",
            ] {
                assert!(!old.contains(name), "{name}");
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_9);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_9} differs from what vy-abi generates: run `cargo run -p vy-cli -- \
             abi-dump 1.9 > {PATH_1_9}` (ABI 1.9 is frozen, SPEC-L.1.2)"
        );
        let spec = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SPEC.md"))
            .unwrap();
        assert!(spec.contains("ABI 1.9 fryst sedan v0.9.0 (SPEC-L.1.2"));
    }

    /// SPEC-I.1.2, SPEC-J.1.2, SPEC-K.1.2, SPEC-L.1.2, SPEC-M.1.2: ABI 1.6
    /// to 1.10 are frozen, all with v0.9.0, the first client that has them.
    /// The committed listings are the ones they were frozen with: their
    /// bytes are pinned as the 1.0 to 1.5 listings' are, so that a change
    /// to a table of `vy-abi` cannot be made green by generating a listing
    /// anew; and `SPEC.md` says that the appendices are frozen, in its
    /// status line and in each of them.
    #[test]
    fn the_listings_of_v0_9_0_are_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        for (minor, part, path, listing, pinned) in [
            (
                6,
                "I",
                PATH_1_6,
                abi_1_6_listing(),
                "5ddc1e2fa8f688989f7dc2ac197deeda7072f3515cfc3fb6dd2e31e2c90f18a4",
            ),
            (
                7,
                "J",
                PATH_1_7,
                abi_1_7_listing(),
                "15a73cc6ebdbe90000fdc1cb336a80c56f5f3ebe964971e484a2c4338e9af146",
            ),
            (
                8,
                "K",
                PATH_1_8,
                abi_1_8_listing(),
                "21385e22be5c2f41d123e6af213a32c33dca7d2a2bcd286b6835bba752caa1eb",
            ),
            (
                9,
                "L",
                PATH_1_9,
                abi_1_9_listing(),
                "c33b119fc5baf42168ee48270858961069b7dced0cb169726c09ac34704866b8",
            ),
            (
                10,
                "M",
                PATH_1_10,
                abi_1_10_listing(),
                "074e76363ffa74fd95b500050c25018aac7de7aaaef84b7d66bc6bca4df28411",
            ),
        ] {
            let committed = fs::read_to_string(root.join(path)).unwrap();
            assert!(
                committed == listing,
                "{path} differs from what vy-abi generates: ABI 1.{minor} is frozen, and a \
                 change to its tables is a change nobody may make (SPEC-{part}.1.2)"
            );
            let digest: String = vy_runtime::sha256(committed.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(
                digest, pinned,
                "{path} is not the listing ABI 1.{minor} was frozen with (SPEC-{part}.1.2)"
            );
            let says = format!("ABI 1.{minor} fryst sedan v0.9.0 (SPEC-{part}.1.2 gäller");
            assert!(status.contains(&says), "{status}");
            let appendix = spec
                .split(&format!("## Bilaga {part}: ABI 1.{minor}\n"))
                .nth(1)
                .expect("the appendix");
            assert!(appendix.contains(&format!(
                "- **[SPEC-{part}.1.2]** ABI 1.{minor} fryses när den första klient som har den släpps."
            )));
        }
    }

    /// SPEC-H.1.2: ABI 1.5 is frozen. The committed listing is the one it
    /// was frozen with: its bytes are pinned as the 1.0 to 1.4 listings'
    /// are, so that a change to the 1.5 tables of `vy-abi` cannot be made
    /// green by generating the listing anew. `SPEC.md` says that the
    /// appendix is frozen, in its status line and in the appendix.
    #[test]
    fn spec_h_1_2_abi_1_5_listing_is_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let committed = fs::read_to_string(root.join(PATH_1_5)).unwrap();
        assert!(
            committed == abi_1_5_listing(),
            "{PATH_1_5} differs from what vy-abi generates: ABI 1.5 is frozen, and a change \
             to its tables is a change nobody may make (SPEC-H.1.2)"
        );
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "c0674c36b77f022be0ec8e5ca1025dde4056a039f7936b98c6b2aa17b0d69513",
            "{PATH_1_5} is not the listing ABI 1.5 was frozen with (SPEC-H.1.2)"
        );
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        assert!(
            status.contains("ABI 1.5 fryst sedan v") && status.contains("(SPEC-H.1.2 gäller"),
            "{status}"
        );
        let appendix = spec
            .split("## Bilaga H: ABI 1.5")
            .nth(1)
            .expect("appendix H");
        assert!(appendix.contains(
            "- **[SPEC-H.1.2]** ABI 1.5 fryses när den första klient som har den släpps."
        ));
    }

    /// SPEC-G.1.2: ABI 1.4 is frozen. The committed listing is the one it
    /// was frozen with: its bytes are pinned as the 1.0 to 1.3 listings'
    /// are, so that a change to the 1.4 tables of `vy-abi` cannot be made
    /// green by generating the listing anew. `SPEC.md` says that the
    /// appendix is frozen, in its status line and in the appendix.
    #[test]
    fn spec_g_1_2_abi_1_4_listing_is_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let committed = fs::read_to_string(root.join(PATH_1_4)).unwrap();
        assert!(
            committed == abi_1_4_listing(),
            "{PATH_1_4} differs from what vy-abi generates: ABI 1.4 is frozen, and a change \
             to its tables is a change nobody may make (SPEC-G.1.2)"
        );
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "80b30f3010f93281ace8c8d1d9f6a0f7001cb56d65e1111dec72a4aa55b8897e",
            "{PATH_1_4} is not the listing ABI 1.4 was frozen with (SPEC-G.1.2)"
        );
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        assert!(
            status.contains("ABI 1.4 fryst sedan v") && status.contains("(SPEC-G.1.2 gäller"),
            "{status}"
        );
        let appendix = spec
            .split("## Bilaga G: ABI 1.4")
            .nth(1)
            .expect("appendix G");
        assert!(appendix.contains("Bilagan fryses med den\nförsta klient som släpps"));
        assert!(appendix.contains(
            "- **[SPEC-G.1.2]** ABI 1.4 fryses när den första klient som har den släpps. \
             Efter det ändras ingenting i den här bilagan inom 1.x"
        ));
    }

    /// SPEC-F.1.1: the committed listing of what 1.3 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.3` prints
    /// it), with imports 39 to 41 and the limits of sound. The listings
    /// of 1.0, 1.1 and 1.2 do not mention any of it.
    #[test]
    fn spec_f_1_1_abi_1_3_listing() {
        let listing = abi_1_3_listing();
        assert!(listing.contains("`abi_version()` returnerar 103"));
        for row in [
            "| 39 | `snd_sample(ptr: i32, len: i32, rate: i32) -> i32` | `(i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |",
            "| 40 | `snd_drop(sound: i32) -> i32` | `(i32) -> i32` | ljud (SPEC-F.2.1) |",
            "| 41 | `snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | ljud (SPEC-F.2.1) |",
            "| ett ljuds längd | 2–4194304 byte, jämnt antal | SPEC-F.2.2 |",
            "| spelningar som ljuder samtidigt | 32 | SPEC-F.2.6 |",
        ] {
            assert!(listing.contains(row), "{row}\n{listing}");
        }
        for old in [abi_listing(), abi_1_1_listing(), abi_1_2_listing()] {
            assert!(!old.contains("snd_"));
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_3);
        let committed =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            committed == listing,
            "{PATH_1_3} differs from what vy-abi generates: ABI 1.3 is frozen (SPEC-F.1.2)"
        );
    }

    /// SPEC-F.1.2: ABI 1.3 is frozen. The committed listing is the one it
    /// was frozen with: its bytes are pinned as the 1.0, 1.1 and 1.2
    /// listings' are, so that a change to the 1.3 tables of `vy-abi`
    /// cannot be made green by generating the listing anew. `SPEC.md`
    /// says that the appendix is frozen, in its status line and in the
    /// appendix.
    #[test]
    fn spec_f_1_2_abi_1_3_listing_is_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let committed = fs::read_to_string(root.join(PATH_1_3)).unwrap();
        assert!(
            committed == abi_1_3_listing(),
            "{PATH_1_3} differs from what vy-abi generates: ABI 1.3 is frozen, and a change \
             to its tables is a change nobody may make (SPEC-F.1.2)"
        );
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "5b9f87c4bfce5361b816d3b0f7682f3e898192d625525ed0c73d4e38d2e494e2",
            "{PATH_1_3} is not the listing ABI 1.3 was frozen with (SPEC-F.1.2)"
        );
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        assert!(
            status.contains("ABI 1.3 fryst sedan v") && status.contains("(SPEC-F.1.2 gäller"),
            "{status}"
        );
        let appendix = spec
            .split("## Bilaga F: ABI 1.3")
            .nth(1)
            .expect("appendix F");
        assert!(appendix.contains("Bilagan fryses med den första klient som släpps"));
        assert!(appendix.contains(
            "- **[SPEC-F.1.2]** ABI 1.3 fryses när den första klient som har den släpps. \
             Efter det ändras ingenting i den här bilagan inom 1.x"
        ));
    }

    /// SPEC-E.1.2: ABI 1.2 is frozen. The committed listing is the one it
    /// was frozen with: its bytes are pinned as the 1.0 and 1.1 listings'
    /// are, so that a change to the 1.2 tables of `vy-abi` cannot be made
    /// green by generating the listing anew. `SPEC.md` says that the
    /// appendix is frozen, in its status line and in the appendix.
    #[test]
    fn spec_e_1_2_abi_1_2_listing_is_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let committed = fs::read_to_string(root.join(PATH_1_2)).unwrap();
        assert!(
            committed == abi_1_2_listing(),
            "{PATH_1_2} differs from what vy-abi generates: ABI 1.2 is frozen, and a change \
             to its tables is a change nobody may make (SPEC-E.1.2)"
        );
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "fdb6458cb0ae7033ca52b22e398970f8c4e31f58f34de82ff52ff8fef965e87c",
            "{PATH_1_2} is not the listing ABI 1.2 was frozen with (SPEC-E.1.2)"
        );
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        assert!(
            status.contains("ABI 1.2 fryst sedan v") && status.contains("(SPEC-E.1.2 gäller"),
            "{status}"
        );
        let appendix = spec
            .split("## Bilaga E: ABI 1.2")
            .nth(1)
            .expect("appendix E");
        assert!(appendix.contains("Bilagan fryses med den första klient som släpps"));
        assert!(appendix.contains(
            "- **[SPEC-E.1.2]** ABI 1.2 fryses när den första klient som har den släpps. \
             Efter det ändras ingenting i den här bilagan inom 1.x"
        ));
    }

    /// SPEC-5.3.5, SPEC-4.2.1, SPEC-2.1.3: the committed listing is exactly
    /// what `vy-abi` generates: six exports, 32 imports, every table of
    /// appendix A and C. A difference means `vy-abi` changed without the
    /// listing, or the other way round; regenerate with
    /// `cargo run -p vy-cli -- abi-dump > docs/ABI-1.0.md`, which after the
    /// freeze is a 1.x-breaking change nobody may make.
    #[test]
    fn spec_5_3_5_abi_listing_is_frozen() {
        let listing = abi_listing();
        assert!(listing.contains("## Exporter (6)"));
        assert!(listing.contains("## Importer (32)"));
        assert!(listing.contains("`vy_event(kind: i32, a: i32, b: i32, c: i32, d: i32) -> i32`"));
        assert!(listing.contains("| -32 | `E_TOO_LARGE` |"));
        assert!(listing.contains("| 9 | `POINTER_LEAVE` |"));
        assert!(listing.contains("| 23 | `slider` | ja |"));
        assert!(listing.contains("| 0x05 | `CLIP_PUSH` | x, y, w, h, radius: f32 | 21 |"));
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH);
        let committed = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {e}; run `cargo run -p vy-cli -- abi-dump > {PATH}`",
                path.display()
            )
        });
        assert!(
            committed == listing,
            "{PATH} differs from what vy-abi generates. The listing is frozen (SPEC-5.3.5): \
             what is wrong is the change to vy-abi, not the file. `cargo run -p vy-cli -- \
             abi-dump` prints what vy-abi gives now"
        );
        // And the file is the one that was frozen: its bytes are pinned, so
        // that a change to the 1.0 tables cannot be made green by
        // generating the listing anew (granskning 0029:3). ABI 1.1 adds
        // tables of its own (SPEC-D.1.1) and leaves this one alone.
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "641abd66f6368e887ae472b67889d1324be3775ad5ff3ffc866ce1bb99543e70",
            "{PATH} is not the listing ABI 1.0 was frozen with (SPEC-5.3.5)"
        );
    }

    /// SPEC-D.1.1: the committed listing of what 1.1 adds is exactly what
    /// `vy-abi` generates (`cargo run -p vy-cli -- abi-dump 1.1` prints
    /// it); the file is frozen and is not written anew (SPEC-D.1.2). The
    /// frozen 1.0 listing does not mention any of it.
    #[test]
    fn spec_d_1_1_abi_1_1_listing() {
        let listing = abi_1_1_listing();
        assert!(listing.contains("`abi_version()` returnerar 101"));
        assert!(listing.contains("| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` |"));
        assert!(listing.contains("| 0x09 | `SPRITE` |"));
        assert!(listing.contains("| `(i32, i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.1) |"));
        assert!(listing.contains("| `(i32) -> i32` | 3D-lagrets modeller (SPEC-D.5.2) |"));
        assert!(listing.contains("| `(i32) -> i32` | display list, 3D-lagret (SPEC-D.5.3) |"));
        assert!(listing.contains("| `(i32, i32) -> i32` | display list, 3D-lagret (SPEC-D.5.4) |"));
        // What a digest of the listing has to notice (granskning före
        // frysningen, sprites, bör 3): the flags of a `MESH`, what the
        // imports read, and every limit of SPEC-D.4 to D.6.
        for row in [
            "| `dl_mesh.flags` | 1 | `olyst`",
            "| `dl_mesh.flags` | 2 | kastar skugga",
            "| `dl_mesh.flags` | 4 | tar emot skugga",
            "| `MAX_VERTICES` | 65536 |",
            "| `MAX_INDICES` | 3000000 |",
            "| `MAX_MODEL_BYTES` | 8359304 |",
            "| `MAX_MAGNITUDE` | 1048576 |",
            "| `LAST_MODEL_ID` | 2147483647 |",
            "| `MAX_MODELS` | 4096 |",
            "| `MAX_MODELS_BYTES` | 67108864 |",
            "| `MAX_MESHES` | 4096 |",
            "| `MAX_TRIANGLES` | 1000000 |",
            "| `MAX_LIST_VERTICES` | 1000000 |",
            "| `SCENE_ARG_BYTES` | 172 |",
            "| `MESH_ARG_BYTES` | 72 |",
            "| `MAX_IMAGE_SIDE` | 1024 |",
            "| `MIN_NEAR, MIN_SHADOW_SIZE` | 9.536743e-7 |",
            "| `SHADOW_MAP_SIDE` | 2048 |",
            // What the page itself writes, the rest of the limits and the
            // numbers of the drawing rules (granskning 0045, fynd 7).
            "| `m3_model` (SPEC-D.5.1) | n: u32; k: u32; n × hörn; k × index: u16 | 8 + 36·n + 2·k |",
            "| ett hörn (SPEC-D.5.1) | x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8 | 36 |",
            "| `dl_scene` (SPEC-D.5.3) | fälten i `SCENE` efter opkoden | 172 |",
            "| `dl_mesh` (SPEC-D.5.4) | m[12]: f32; image: i32; tint[3], gloss: f32; flags: i32 | 72 |",
            "| `MAX_COLOUR` | 2 |",
            "| `sprite::MAX_MAGNITUDE` | 16777216 |",
            "| `sprite::MAX_EDGE` | 2147483648 |",
            "| `SAMPLES` | (6, 14), (14, 10), (2, 6), (10, 2) |",
            "| `GLOSS_EXPONENT` | 8 + 120 · gloss |",
            "| `SHADOW_OFFSET` | 2.8 |",
            "| `SHADOW_MARGIN_DIVISOR` | 1000 |",
            "| `SHADOW_TAPS` | 3 × 3 |",
        ] {
            assert!(listing.contains(row), "the listing lacks: {row}");
        }
        assert_eq!(m3::MIN_NEAR, m3::MIN_SHADOW_SIZE);
        let frozen = abi_listing();
        assert!(frozen.contains("`abi_version()` returnerar 100"));
        assert!(!frozen.contains("dl_sprite") && !frozen.contains("SPRITE"));
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH_1_1);
        let committed = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {e}; run `cargo run -p vy-cli -- abi-dump 1.1 > {PATH_1_1}`",
                path.display()
            )
        });
        assert!(
            committed == listing,
            "{PATH_1_1} differs from what vy-abi generates. The listing is frozen \
             (SPEC-D.1.2): what is wrong is the change to vy-abi, not the file. `cargo run -p \
             vy-cli -- abi-dump 1.1` prints what vy-abi gives now"
        );
    }

    /// SPEC-D.1.2: ABI 1.1 is frozen. The committed listing is the one it
    /// was frozen with: its bytes are pinned as the 1.0 listing's are
    /// (SPEC-5.3.5), so that a change to the 1.1 tables of `vy-abi` cannot
    /// be made green by generating the listing anew. `SPEC.md` says that
    /// the appendix is frozen, in its status line and in the appendix.
    #[test]
    fn spec_d_1_2_abi_1_1_listing_is_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let committed = fs::read_to_string(root.join(PATH_1_1)).unwrap();
        assert!(
            committed == abi_1_1_listing(),
            "{PATH_1_1} differs from what vy-abi generates: ABI 1.1 is frozen, and a change \
             to its tables is a change nobody may make (SPEC-D.1.2)"
        );
        let digest: String = vy_runtime::sha256(committed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, "f46b08539c5dcb01ee0f4a97ca1d844a7bb79d7ddab8fbbeed6211338c0dc3a6",
            "{PATH_1_1} is not the listing ABI 1.1 was frozen with (SPEC-D.1.2)"
        );
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        assert!(
            status.contains("ABI 1.1 fryst sedan v") && status.contains("(SPEC-D.1.2 gäller"),
            "{status}"
        );
        let appendix = spec
            .split("## Bilaga D: ABI 1.1")
            .nth(1)
            .expect("appendix D");
        assert!(appendix.contains("Bilagan fryses med den första klient som släpps"));
        assert!(appendix.contains(
            "- **[SPEC-D.1.2]** ABI 1.1 fryses när den första klient som har den släpps. \
             Efter det ändras ingenting i den här bilagan inom 1.x"
        ));
    }

    /// The frozen parts of `SPEC.md`, each text under its key: a part
    /// whole, every line of it in order from its heading to its last
    /// line that is not empty, under `DEL-<part>`; a numbered sentence under its id, with its whole
    /// line as the text; and the table rows of a part under
    /// `TABELLER-<part>`. The part is what is frozen (granskning 0046,
    /// fynd 2); the sentences and the tables say which of it has changed.
    fn frozen_text(spec: &str) -> Vec<(String, String)> {
        const PARTS: [(&str, &str); 13] = [
            ("## 5. ABI", "5"),
            ("## Bilaga A: ABI-konstanter", "A"),
            ("## Bilaga C: display list-opkoder", "C"),
            ("## Bilaga D: ABI 1.1", "D"),
            ("## Bilaga E: ABI 1.2", "E"),
            ("## Bilaga F: ABI 1.3", "F"),
            ("## Bilaga G: ABI 1.4", "G"),
            ("## Bilaga H: ABI 1.5", "H"),
            ("## Bilaga I: ABI 1.6", "I"),
            ("## Bilaga J: ABI 1.7", "J"),
            ("## Bilaga K: ABI 1.8", "K"),
            ("## Bilaga L: ABI 1.9", "L"),
            ("## Bilaga M: ABI 1.10", "M"),
        ];
        let mut out = Vec::new();
        for (heading, part) in PARTS {
            let mut lines = spec.lines().skip_while(|l| *l != heading);
            assert_eq!(lines.next(), Some(heading), "SPEC.md has no such part");
            let mut whole = format!("{heading}\n");
            let mut tables = String::new();
            for line in lines.take_while(|l| !l.starts_with("## ")) {
                whole.push_str(line.trim_end());
                whole.push('\n');
                if let Some(rest) = line.strip_prefix("- **[") {
                    let id = rest.split(']').next().unwrap_or_default();
                    assert!(id.starts_with("SPEC-"), "{line}");
                    out.push((id.to_string(), line.trim_end().to_string()));
                } else if line.starts_with('|') {
                    tables.push_str(line.trim_end());
                    tables.push('\n');
                }
            }
            if !tables.is_empty() {
                out.push((format!("TABELLER-{part}"), tables));
            }
            // The empty lines after a part belong to what comes after it:
            // an appendix added after this one does not change this one
            // (granskning 0046, U1).
            while whole.ends_with("\n\n") {
                whole.pop();
            }
            out.push((format!("DEL-{part}"), whole));
        }
        out
    }

    /// SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2,
    /// SPEC-H.1.2, SPEC-I.1.2, SPEC-J.1.2, SPEC-K.1.2, SPEC-L.1.2,
    /// SPEC-M.1.2: the frozen text is the text that was frozen.
    /// `docs/SPEC-fryst.txt` holds a digest of each frozen part whole, §5
    /// and appendices A and C (ABI 1.0) and D to M (ABI 1.1 to 1.10), and
    /// of every numbered sentence and the tables in them. A
    /// line that has changed, come or gone, with or without a number,
    /// fails here: nobody may change a frozen part, and the listings only
    /// hold the tables (granskning 0045, fynd 8; 0046, fynd 2). What a
    /// later minor version adds stands in an appendix of its own.
    ///
    /// The frozen text leans on sentences outside it, which may change
    /// but have to stay and be about the same thing (fynd 14): every
    /// sentence it refers to exists.
    #[test]
    fn spec_d_1_2_the_frozen_text_is_as_it_was_frozen() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let file = fs::read_to_string(root.join("docs/SPEC-fryst.txt")).unwrap();
        let pinned: Vec<(&str, &str)> = file
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.split_once(' ').expect("a key and a digest"))
            .collect();
        let text = frozen_text(&spec);
        let digest = |t: &str| -> String {
            vy_runtime::sha256(t.as_bytes())[..8]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let mut wrong = Vec::new();
        for (key, t) in &text {
            let now = digest(t);
            let was: Vec<&str> = pinned
                .iter()
                .filter(|(k, _)| k == key)
                .map(|(_, d)| *d)
                .collect();
            match was[..] {
                [d] if d == now => {}
                [_] => wrong.push(format!(
                    "{key} is not as it was frozen: nothing in a frozen part is ever changed \
                     (SPEC-5.3.5, SPEC-D.1.2)"
                )),
                [] => wrong.push(format!(
                    "{key} is new in a frozen part: what a later minor version adds stands \
                     in an appendix of its own (SPEC-D.1.2)"
                )),
                _ => wrong.push(format!("{key} stands twice in docs/SPEC-fryst.txt")),
            }
        }
        for (key, _) in &pinned {
            if !text.iter().any(|(k, _)| k == key) {
                wrong.push(format!(
                    "{key} is gone from SPEC.md: a frozen sentence keeps its id and its text"
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // The thirteen parts are pinned whole, so no line of them can go with
        // its line in the file: the file is the one of the freeze. For ABI
        // 1.0 it has 33 sentences, the tables of appendices A and C, and
        // three parts, which the text of v0.3.0 gives too.
        for part in [
            "DEL-5", "DEL-A", "DEL-C", "DEL-D", "DEL-E", "DEL-F", "DEL-G", "DEL-H", "DEL-I",
            "DEL-J", "DEL-K", "DEL-L", "DEL-M",
        ] {
            assert!(
                pinned.iter().any(|(k, _)| *k == part),
                "{part} is not pinned"
            );
        }
        assert_eq!(pinned.len(), 336, "the keys of the freeze");
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-D.1.2"));
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-E.1.2"));
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-F.1.2"));
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-F.3.1"));
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-G.1.2"));
        for part in ["H", "I", "J", "K", "L", "M"] {
            let id = format!("SPEC-{part}.1.2");
            assert!(pinned.iter().any(|(k, _)| *k == id), "{id} is not pinned");
        }
        assert!(pinned.iter().any(|(k, _)| *k == "SPEC-5.3.5"));

        // The files the frozen text names exist: it can never name others.
        for (key, t) in &text {
            if !key.starts_with("DEL-") {
                continue;
            }
            for name in t.split('`').skip(1).step_by(2) {
                if name.starts_with("docs/") {
                    assert!(
                        root.join(name).is_file(),
                        "{key} names {name}, which is not there"
                    );
                }
            }
        }

        // What the frozen text refers to exists.
        let ids: Vec<&str> = spec
            .lines()
            .filter_map(|l| l.strip_prefix("- **["))
            .filter_map(|rest| rest.split(']').next())
            .collect();
        for (key, t) in &text {
            for (at, _) in t.match_indices("SPEC-") {
                let id: String = t[at..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
                    .collect();
                let id = id.trim_end_matches('.');
                assert!(
                    ids.contains(&id),
                    "{key} refers to {id}, which SPEC.md does not have"
                );
            }
        }
    }

    /// SPEC-5.3.5, SPEC-D.1.2, SPEC-H.1.2: an ABI version that is not
    /// frozen is not released. A minor version under work is said to be so in the
    /// status line of `SPEC.md`, in the very words the release workflow
    /// refuses to release on and the Mac and Windows workflows name their
    /// test builds by; all three look for those words.
    ///
    /// The line has the words exactly when this build carries a minor
    /// version that is not frozen. Today it carries 1.10, which is frozen
    /// (`the_listings_of_v0_9_0_are_frozen`), so it has none.
    /// `FROZEN_MINOR` is raised only in the commit that freezes a version
    /// and pins its listing.
    #[test]
    fn an_abi_under_work_is_not_released() {
        const WORDS: &str = "under arbete (bilaga";
        /// The highest minor version of ABI 1 that is frozen.
        const FROZEN_MINOR: u32 = 10;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for workflow in ["release.yml", "macos-app.yml", "windows-prov.yml"] {
            let text = fs::read_to_string(root.join(".github/workflows").join(workflow)).unwrap();
            assert!(
                text.contains(&format!("grep -q '{WORDS}' SPEC.md")),
                "{workflow} does not look for the status line's words"
            );
        }
        let spec = fs::read_to_string(root.join("SPEC.md")).unwrap();
        let status = spec
            .lines()
            .find(|l| l.starts_with("Version "))
            .expect("the status line of SPEC.md");
        let under_work = vy_abi::ABI_MINOR > FROZEN_MINOR;
        assert_eq!(
            status.contains(WORDS),
            under_work,
            "this build carries ABI 1.{}, and 1.{FROZEN_MINOR} is the highest that is frozen: \
             the status line has the words `{WORDS}` exactly while a version is under work: \
             {status}",
            vy_abi::ABI_MINOR
        );
        assert!(
            status.contains(&format!("ABI 1.{FROZEN_MINOR} fryst sedan v")),
            "{status}"
        );
    }
}
