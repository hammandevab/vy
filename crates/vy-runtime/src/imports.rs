//! The imports of namespace `vy` as a table, for an engine that is not
//! wasmtime (webbvisningen, docs/webb/W0.md): each one's name, and its rule
//! called with the arguments as the bits an engine holds them in.
//!
//! The rules are the same functions [`crate::host`] and `sealed.rs` define
//! and the client's engine links with their typed signatures. An engine
//! that calls through this table settles the fuel the rule owes
//! ([`Host::take_pending_fuel`]) after each call, as the client's does.

use crate::host::{self, Host, MsgKind};
use crate::page::PageMemory;
use crate::sealed;

/// One import: its name, and its rule. The arguments are in the order of
/// the import's signature (`vy_abi::import`): an `i32` in the low 32 bits,
/// an `f32` as its bits in the low 32 bits, an `i64` whole. The result is
/// the same way, and 0 for an import without one.
pub struct Import {
    /// The import's name in namespace `vy`.
    pub name: &'static str,
    /// The rule.
    pub call: fn(&mut Host, &mut dyn PageMemory, &[u64]) -> u64,
}

/// Every import of ABI 1.0 to 1.9, in the order the client links them.
pub fn imports() -> &'static [Import] {
    &IMPORTS
}

/// The import called `name`, and its index in [`imports`].
pub fn import(name: &str) -> Option<(usize, &'static Import)> {
    IMPORTS.iter().enumerate().find(|(_, i)| i.name == name)
}

static IMPORTS: [Import; 83] = [
    Import {
        name: "abi_version",
        call: |_, _, _| host::abi_version() as u32 as u64,
    },
    Import {
        name: "log",
        call: |host, mem, a| {
            host::log(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "request_frame",
        call: |host, _, _| {
            host::request_frame(host);
            0
        },
    },
    Import {
        name: "exit",
        call: |host, _, a| {
            host::exit(host, a[0] as u32 as i32);
            0
        },
    },
    Import {
        name: "dl_begin",
        call: |host, _, _| host::dl_begin(host) as u32 as u64,
    },
    Import {
        name: "dl_end",
        call: |host, _, _| host::dl_end(host) as u32 as u64,
    },
    Import {
        name: "dl_rect",
        call: |host, _, a| {
            host::dl_rect(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
                a[5] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_text",
        call: |host, mem, a| {
            host::dl_text(
                host,
                mem,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                a[3] as u32 as i32,
                a[4] as u32 as i32,
                a[5] as u32 as i32,
            ) as u64
        },
    },
    Import {
        name: "dl_image",
        call: |host, _, a| {
            host::dl_image(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                a[4] as u32 as i32,
                a[5] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_sprite",
        call: |host, _, a| {
            host::dl_sprite(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                a[4] as u32 as i32,
                a[5] as u32 as i32,
                a[6] as u32 as i32,
                a[7] as u32 as i32,
                a[8] as u32 as i32,
                a[9] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "m3_model",
        call: |host, mem, a| {
            host::m3_model(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "m3_drop",
        call: |host, _, a| host::m3_drop(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_scene",
        call: |host, mem, a| host::dl_scene(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_mesh",
        call: |host, mem, a| {
            host::dl_mesh(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_look",
        call: |host, mem, a| host::dl_look(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_light",
        call: |host, mem, a| host::dl_light(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_glass",
        call: |host, mem, a| {
            host::dl_glass(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_shade",
        call: |host, mem, a| host::dl_shade(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_grade",
        call: |host, mem, a| host::dl_grade(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_relief",
        call: |host, mem, a| host::dl_relief(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_path",
        call: |host, mem, a| {
            host::dl_path(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                f32::from_bits(a[3] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_clip_push",
        call: |host, _, a| {
            host::dl_clip_push(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_clip_pop",
        call: |host, _, _| host::dl_clip_pop(host) as u32 as u64,
    },
    Import {
        name: "text_style",
        call: |host, _, a| {
            host::text_style(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "text_measure",
        call: |host, mem, a| {
            host::text_measure(
                host,
                mem,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u64
        },
    },
    Import {
        name: "text_caret",
        call: |host, mem, a| {
            host::text_caret(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u64
        },
    },
    Import {
        name: "key_down",
        call: |host, _, a| host::key_down(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "ime_begin",
        call: |host, _, a| {
            host::ime_begin(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "ime_end",
        call: |host, _, _| host::ime_end(host) as u32 as u64,
    },
    Import {
        name: "pointer_lock",
        call: |host, _, a| host::pointer_lock(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "id_sign",
        call: |host, mem, a| {
            host::id_sign(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "msg_device",
        call: |host, mem, a| {
            host::msg_request(
                host,
                mem,
                "msg_device",
                MsgKind::Device,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "msg_seal",
        call: |host, mem, a| {
            host::msg_request(
                host,
                mem,
                "msg_seal",
                MsgKind::Seal,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "msg_open",
        call: |host, mem, a| {
            host::msg_request(
                host,
                mem,
                "msg_open",
                MsgKind::Open,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "msg_hold",
        call: |host, mem, a| {
            sealed::msg_hold(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "msg_measure",
        call: |host, _, a| {
            sealed::msg_measure(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_letter",
        call: |host, _, a| {
            sealed::dl_letter(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                a[4] as u32 as i32,
                a[5] as u32 as i32,
                a[6] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "sem_letter",
        call: |host, _, a| {
            sealed::sem_letter(host, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "msg_talk",
        call: |host, mem, a| {
            sealed::msg_talk(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_compose",
        call: |host, _, a| {
            sealed::dl_compose(
                host,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
                f32::from_bits(a[5] as u32),
                a[6] as u32 as i32,
                a[7] as u32 as i32,
                a[8] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_find",
        call: |host, _, a| {
            sealed::dl_find(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
                a[5] as u32 as i32,
                a[6] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "msg_forward",
        call: |host, _, a| {
            sealed::msg_forward(host, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "msg_copy",
        call: |host, _, a| sealed::msg_copy(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "msg_drop",
        call: |host, _, a| sealed::msg_drop(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "m3_skin",
        call: |host, mem, a| {
            host::m3_skin(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_bend",
        call: |host, mem, a| {
            host::dl_bend(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_sparks",
        call: |host, mem, a| {
            host::dl_sparks(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_trail",
        call: |host, mem, a| {
            host::dl_trail(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_toon",
        call: |host, mem, a| host::dl_toon(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_focus",
        call: |host, mem, a| host::dl_focus(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_rim",
        call: |host, mem, a| host::dl_rim(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_air",
        call: |host, mem, a| host::dl_air(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_water",
        call: |host, mem, a| {
            host::dl_water(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "dl_many",
        call: |host, mem, a| {
            host::dl_many(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_matter",
        call: |host, mem, a| host::dl_matter(host, mem, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_cut",
        call: |host, _, a| {
            host::dl_cut(host, a[0] as u32 as i32, f32::from_bits(a[1] as u32)) as u32 as u64
        },
    },
    Import {
        name: "dl_mirror",
        call: |host, _, a| {
            host::dl_mirror(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_far",
        call: |host, _, a| {
            host::dl_far(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_sheer",
        call: |host, _, a| {
            host::dl_sheer(host, a[0] as u32 as i32, f32::from_bits(a[1] as u32)) as u32 as u64
        },
    },
    Import {
        name: "dl_clouds",
        call: |host, _, a| {
            host::dl_clouds(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "dl_wind",
        call: |host, _, a| {
            host::dl_wind(
                host,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
            ) as u32 as u64
        },
    },
    Import {
        name: "snd_sample",
        call: |host, mem, a| {
            host::snd_sample(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "snd_drop",
        call: |host, _, a| host::snd_drop(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "snd_play",
        call: |host, _, a| {
            host::snd_play(
                host,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "fetch_begin",
        call: |host, mem, a| {
            host::fetch_begin(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
                a[4] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "fetch_poll",
        call: |host, _, a| host::fetch_poll(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "fetch_read",
        call: |host, mem, a| {
            host::fetch_read(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "fetch_cancel",
        call: |host, _, a| host::fetch_cancel(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "state_put",
        call: |host, mem, a| {
            host::state_put(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "state_get",
        call: |host, mem, a| {
            host::state_get(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "state_delete",
        call: |host, mem, a| {
            host::state_delete(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "navigate",
        call: |host, mem, a| {
            host::navigate(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "link_register",
        call: |host, mem, a| {
            host::link_register(
                host,
                mem,
                a[0] as u32 as i32,
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
                a[5] as u32 as i32,
                a[6] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "now_ms",
        call: |host, _, _| host::now_ms(host) as u64,
    },
    Import {
        name: "res_read",
        call: |host, mem, a| {
            host::res_read(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                a[3] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "res_ready",
        call: |host, _, a| host::res_ready(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "dl_picture",
        call: |host, _, a| {
            host::dl_picture(
                host,
                f32::from_bits(a[0] as u32),
                f32::from_bits(a[1] as u32),
                f32::from_bits(a[2] as u32),
                f32::from_bits(a[3] as u32),
                a[4] as u32 as i32,
                a[5] as u32 as i32,
                a[6] as u32 as i32,
                a[7] as u32 as i32,
                a[8] as u32 as i32,
                a[9] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "random",
        call: |host, mem, a| {
            host::random(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "clipboard_read",
        call: |host, mem, a| {
            host::clipboard_read(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "clipboard_write",
        call: |host, mem, a| {
            host::clipboard_write(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
    Import {
        name: "sem_node",
        call: |host, mem, a| {
            host::sem_node(
                host,
                mem,
                a[0] as u32 as i32,
                a[1] as u32 as i32,
                a[2] as u32 as i32,
                f32::from_bits(a[3] as u32),
                f32::from_bits(a[4] as u32),
                f32::from_bits(a[5] as u32),
                f32::from_bits(a[6] as u32),
                a[7] as u32 as i32,
                a[8] as u32 as i32,
            ) as u32 as u64
        },
    },
    Import {
        name: "snd_open",
        call: |host, _, a| host::snd_open(host, a[0] as u32 as i32) as u32 as u64,
    },
    Import {
        name: "snd_scene",
        call: |host, mem, a| {
            host::snd_scene(host, mem, a[0] as u32 as i32, a[1] as u32 as i32) as u32 as u64
        },
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The table has every import of the ABI once, under its name, and
    /// nothing else (SPEC-5.2.1..5.2.13 and the appendices).
    #[test]
    fn the_table_has_every_import_once() {
        let abi: Vec<&str> = vy_abi::imports().map(|(sig, _)| sig.name).collect();
        let mut ours: Vec<&str> = imports().iter().map(|i| i.name).collect();
        assert_eq!(ours.len(), abi.len());
        ours.sort_unstable();
        ours.dedup();
        assert_eq!(ours.len(), abi.len(), "a name twice");
        for name in abi {
            assert!(import(name).is_some(), "{name} missing");
        }
    }
}
