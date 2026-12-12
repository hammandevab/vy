# ABI 1.5: ljus, glas och linjärt ljus (under arbete)

Skrivet av byggagenten den 12 december 2026, grenen `abi-15` (PR 31).

## Varför

Ägaren den 11 december: äkta genomskinlighet, eld som lyser upp omgivningen och "en dubbelt så
snygg motor". Det går inte inom 1.4: 3D-lagret har bara ogenomskinliga `MESH`, solen som enda ljus
och färger i 8 bitar. Ägaren bad också att inte lägga så mycket kraft på att frysa: produkten är
inte lanserad, och den senaste versionen med nya ABI-versioner är det som byggs vidare på.

## Vad som är byggt

- SPEC bilaga H, under arbete: `dl_look`/`LOOK`, `dl_light`/`LIGHT`, `dl_glass`/`GLASS`
  (importerna 43–45, opkoderna 0x0C–0x0E). Hotanalysen står i
  `docs/reviews/hotanalys-ljus-och-glas.md`.
- Referensen i `vy-render` (`scene3d.rs`) och grafikkortets väg (`gl3d.rs`): punktljus, glas som
  läggs över eller adderas, och med `LOOK` en bild i linjärt ljus med himlens spegling, dis mot
  solen, glöd och tonkurva.
- SDK:t (`Frame::look`, `light`, `glass`), mocken, `docs/ABI-1.5.md` (genererad, inte låst) och
  ett avsnitt i `docs/SDK.md`.

## Efter granskning 0078

Fynden och vad som gjordes står i granskningssidan. Två saker utanför bilagan:

- **Kodbasen (SPEC-12.3.1, tokens):** `vy-shell` med `SPEC.md` och `CLAUDE.md` gick till
  402 548 tokens. Ljudet flyttades till en egen crate, `vy-audio`; efter det 389 934.
- **Binären (SPEC-12.3.1, 25 MB):** Linux-klienten blev 25 063 744 byte i CI (main: 24 998 968).
  `winit` och `arboard` byggs nu för storlek, som X11- och Wayland-craten under winit redan
  gjorde: 127 848 byte mindre i ett lokalt bygge (25 050 048 före, 24 922 200 efter). Ingen av dem
  gör något av en frames ritning; softbuffer står kvar på opt-level 3. Nästa gång klienten växer
  finns inte mycket kvar att ta så: det mesta som är stort är kompilatorn (cranelift, wasmparser),
  texten och fönstret.

## Vad som återstår före frysningen

- Arena ritar med 1.5 från Arena 16 (nästa PR), med guldbilder i linjärt ljus.
- Ägarens beslut att frysa bilaga H, och sedan en release.
