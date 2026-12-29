# vy-shell-delning: sandlådan och meddelandena i egna lådor

Ägarens ombud 18 december: vy-shell är 399 173 token av 400 000 (SPEC-12.3.1) när Brevs PR #90 är
inne, så nästa ändring i fönstret fäller grinden. Gör verkligt utrymme, minst 25 000 token, genom
att flytta ut delar som står för sig själva, som vy-keys.

## Vad som flyttade

| Låda | Var förut | Byte | Beror på |
| --- | --- | --- | --- |
| `crates/vy-sandbox` | `crates/vy-shell/src/sandbox.rs` | 52 972 | libc (Unix), windows-sys (Windows) |
| `crates/vy-ipc` | `crates/vy-shell/src/ipc.rs` | 86 763 | vy-abi, vy-dl, vy-render, vy-runtime, vy-sandbox |

- Filerna är flyttade med `git mv` och oförändrade, utom att `vy-ipc` säger `vy_sandbox::Report`
  där det stod `crate::sandbox::Report`, att båda har `#![deny(missing_docs)]` som vy-shell, och en
  rad i sandlådans dokumentation som nu säger `vy_shell::process`.
- `vy-shell` återexporterar dem: `pub use vy_sandbox as sandbox;` och `pub use vy_ipc as ipc;`.
  Varje sökväg (`vy_shell::ipc::ToShell`, `vy_shell::sandbox::lockdown`, `crate::ipc::…` inne i
  vy-shell) är densamma, så vy-shell, vy-cli, fuzz och verktygen är oförändrade.
- Sandlådans funktioner i windows-sys och libc står nu under vy-sandbox. vy-shell behåller
  `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging` och `Win32_Foundation` för `ShellExecuteW`.
  Inget nytt externt beroende; Cargo.lock får bara de två lådorna. vy-sandbox går igenom clippy
  för `x86_64-pc-windows-gnu` här; vy-shell för Windows prövas av CI.

## Valet

- **ipc** är ren logik, meddelanden och deras byte, och vy-shell når den bara genom typerna. Den
  beror inte på något i vy-shell utom sandlådans rapport.
- **Sandlådan** är plattformskod som beror på operativsystemet och inget i vy-shell.
- Brevs del av fönstret (`shell/brev.rs`, 38 528 byte) är metoder på `Shell` och dess flikar och
  hade krävt ett gränssnitt att lyfta ut. Kontopanelen (`account.rs`, 15 502) är för liten.
  `code_cache.rs` (39 501) har tester som kör hela skalet.

## Prövat

- Token (SPEC-12.3.1, med SPEC.md och CLAUDE.md): vy-shell 364 271 (förut 399 173), marginal
  35 729. vy-ipc 65 281, vy-sandbox 57 014.
- Två tester ändras utan att något de prövar ändras: kontrollen att lagringsfilen hålls till
  taken stod sist i ipc:s test av taken och använde `vy_shell::storage`, och står nu som eget
  test i `storage.rs` (`spec_9_3_2_the_storage_file_is_held_to_the_caps`); `review_0114` läser
  sandlådans källa i `crates/vy-sandbox/src/lib.rs`.

## Kvar

- CLAUDE.md:s lista under Struktur nämner varken vy-keys eller de två nya lådorna. Byggagenten
  ändrar inte CLAUDE.md på en annan agents ord; raderna att lägga till står i rapporten.

## Tredje lådan: handkontrollerna (24 december)

Ljudlistan (ABI 1.10) förde vy-shell till 401 263 token. `crates/vy-shell/src/pad.rs` (20 813 byte) är
nu `crates/vy-pad`, som beror på vy-abi och, på Windows, på de tre delar av windows-sys som den redan
använde. Den är oförändrad utom `#![deny(missing_docs)]`, och `vy_shell::pad` är den. `sounds_sent`, som
lägger spelningar i rad i ett meddelande, står nu i vy-ipc bredvid meddelandet. Inget nytt externt
beroende.

## Fjärde lådan: bildtiden (29 december)

Öppningen för en egen tecknare (`docs/notes/egen-tecknare.md`) förde vy-shell till 401 209 token.
`crates/vy-shell/src/pace.rs` (16 999 byte) är nu `crates/vy-pace`, som inte beror på något: mätaren bakom
"Bildtid" i devtools, och `PageDraw` och `Drawer`, som är det en tecknare svarar med. Den är oförändrad utom
`#![deny(missing_docs)]` och en länk i dokumentationen, och `vy_shell::pace` är den. Inget nytt externt beroende.

`vy-render` stod också nära taket. `layer_time.rs` (4 127 byte), som tar tiden på ett 3D-lager på grafikkortet, ligger
därför i samma låda, och `vy_render::layer_time` är den.
