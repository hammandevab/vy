# Konformanssvit

- `cases.toml` – fallen: modul, logisk storlek, skala, antal frames, beviljade `capabilities`,
  `resources`, inspelade svar (`fetch`), sparade värden (`state`) och `events` som spelas upp före
  sista framen (körs av `vy-cli conformance`). `state = [{key = "…", value = "…"}]` är vad ett
  tidigare besök sparade (SPEC-5.2.9), värdet som text eller med `hex = "…"` som byte i
  hexadecimal; bara i ett fall som beviljar `storage` och högst vad manifestets kvot rymmer.
  `identity = {name, account, key, service, service_key, issued, expires, origin, answer}` är vem
  användaren är för en sida vars manifest begär `identity` (SPEC-G.2.8): fallet är sin egen
  ID-tjänst, med påhittade nycklar som bara finns i fallet, och `answer` är användarens svar på
  klientens fråga, `"yes"` eller `"no"`. `level` (valfri, 1–255) är certifikatets nivå, 1 (namn och
  lösenord) när fallet inte anger den. Utan `identity` finns ingen att fråga om.
  `messaging = {answer, peer, seed}` gäller en sida vars manifest begär `messaging` (SPEC-J.2.10):
  `answer` är svaret på frågan om sajten får skicka och ta emot brev i användarens namn, `peer`
  svaret på frågan om en ny motpart, och `seed` (32 byte i hexadecimal) är fröet till all slump
  plånboken använder, så att samma fall ger samma kuvert byte för byte. Kontot är fallets
  `identity`; utan den, eller utan `messaging`, är varje svar nej.
  Ett fall utan `storage` bland sina `capabilities` kör en sida som begär lagring utan den. Strängar skrivs `"…"` utan escapes eller som TOML-literalsträngar `'…'`,
  som får innehålla `"` (ett inspelat JSON-svar i `body`) men inte `'`. Händelserna är både indata (pekare, tangenter, text, rullning, fokus)
  och värdhändelser: `visibility`, `budget`, `resize`, `suspend`, `reinit` och `fetch_done`,
  var och en med valfritt `after_frames = N` som begränsar hur många frames som körs före den.
- `golden/<modul>-<WxH>@<scale>[-<tillstånd>].png` – guldbilder, en per referensmodul, storlek,
  DPI och scriptat tillstånd (från M1).
- `golden/shell-<modul>-<WxH>@<scale>[-<tillstånd>].png` – skalfall (`shell = true`, från M3):
  modulen körs med sitt utkast i en flikprocess under det huvudlösa skalet (`vy-cli --tab`), och
  bilden är hela fönstret `width × height` med chromen – flikrad, adressfält, markörer, pluppar –
  över sidytan (SPEC-9.6.1, SPEC-11.3.2). Lokala filer körs i begränsat läge (SPEC-7.4.3). Inga
  events, inget träd, inga `capabilities`. Samma bild tas med `vy-shell --screenshot <png> --size
  WxH --manifest <utkast> <modul>`. Med `address = "vy://…"` tas sidan som hämtad därifrån:
  sviten signerar paketet med sin egen nyckel och verifierar det (SPEC-7.4.2), så standardpolicyn
  avgör grants (SPEC-8.2.3) med adressens auktoritet som sidans egen origin (SPEC-9.5.1); en
  capability policyn frågar om (`net` till annan origin, `clipboard`, `persist_frame`) ger frågan
  med Tillåt/Neka, som står i klientens egen rad, där adressen annars står, utan att flytta
  sidan (`shell-chat-800x600@1-ask`; SPEC-11.3.8).
- `semantic/<modul>.json` – förväntat semantiskt träd (från M1).
- `sound/<namn>.txt` – vad sidan ber om av ljudlistan (ABI 1.10, bilaga M), för ett fall med
  `sound = "<namn>"`: varje öppnad fil och varje lista i ord, med de röster som är nya eller ändrade
  sedan listan före. Det är vad varje klient ska få av sidan. De två sista raderna är ett facit för Vys
  egen blandning i högtalare och hörlurar (SPEC-11.3.15), som en annan klient gör på sitt sätt
  (SPEC-M.3.8). En avvikelse skrivs till `<namn>.txt.new`.
- `manifests/<modul>.json` – manifestutkast (`vy_manifest::Draft`, samma fil som
  `vy-publish build --manifest` läser; kanonisk CBOR på tråden), ett per modul: inga hashar,
  storlekar eller signatur, resurser som sökvägar relativt utkastet med `mime` och bildens
  `w`/`h`. Sviten fyller i modulen och fallets resurser och kör `Manifest::validate`:
  `memory_max` mot modulens initiala minne (SPEC-8.1.3) och som minnestak för körningen
  (SPEC-4.2.4), bildresursers `w`/`h` mot filerna (SPEC-8.1.2), gränserna i §4 och §8. Fallets
  `resources` måste namnge utkastets filer i samma ordning (SPEC-4.5.1) och en storlek fallet
  anger måste vara manifestets; värden får storleken ur manifestet. Fallet får bara bevilja
  vad manifestet begär (SPEC-8.2.2), en sida med `textbox`-noder måste begära `ime`
  (SPEC-10.4.2), `net.origins` avgör vilka adresser `fetch_begin` får nå (SPEC-5.2.8) och
  `storage.quota_kb` är lagringens kvot (SPEC-9.3.1).

Pixeldiff-gränsen är 0,1 % (SPEC-12.2.2); en pixel räknas som avvikande om någon kanal skiljer sig.
Ett fall vars semantiska träd har `textbox`-noder måste höra till ett manifest som begär `ime`
(SPEC-10.4.2). Tab (`key_down` 43) når aldrig modulen: värden flyttar fokus genom trädet och
skickar `FOCUS` (SPEC-10.3.1). Varje modul
under `modules/` ska ha minst två fall och ett semantiskt träd, och inga guldbilder får sakna
fall (SPEC-12.1.2, `spec_12_1_2_conformance_defines_client`).
Vid avvikelse skrivs den faktiska bilden till `golden/<namn>.png.new` (ignoreras av git).
Ett guldbyte (`cargo run -p vy-cli -- conformance --update`) är ett eget commit med `golden:` som
prefix och en motivering i PR:en.

**Budget (SPEC-12.2.4).** Varje frame i ett modulfall mäts i bränsle, och bildens rasterisering i
arbetsenheter, mot budgeten på 8 ms (8 000 000 bränsle, SPEC-5.3.3). Ett fall där någon frame går
över, eller där rasteriseringen avbryts, underkänns – också med `--update`, som då inte skriver
någon guldbild. Undantaget är ett fall som självt skriptar en `budget`-händelse: det handlar om
överskridandet. Gränsen höjs aldrig för ett falls skull; det är sidan som rättas.
`cargo run -p vy-cli -- conformance --stats [fallprefix..]` skriver under varje fall antalet
frames, den dyraste framen (nummer, bränsle, andel av budgeten), sista framens bränsle,
rasteriseringens andel av sin budget och minnet i wasm-sidor, och sist körningens dyraste frame.
Med ett eller flera prefix körs bara de fall vars namn börjar så. Skalfall mäts inte: modulen körs
där i en flikprocess som sviten inte ser in i. `vy-publish build` och `vy-dev build` kör sidan utan
händelser (SPEC-13.4.1), så en frame efter inmatning mäts bara här: en sida med textfält, listor
eller sparad data ska ha ett fall med sin värsta indata.

## Running the suite against another client

The suite defines a Vy client (SPEC-12.1.2), and it is published with every release as
`vy-conformance-<version>.zip` (`tools/package_conformance.sh`): `cases.toml`, the goldens, the
semantic trees, the manifest drafts, the built reference modules under `target/wasm/` and the image
resources, in this repository's layout, with `SHA256SUMS`. `vy-cli conformance --root <dir>` runs
it with this project's headless host. Another client passes when it produces, for every case, the
same image and (where the case names one) the same semantic tree.

**Input of a case.** Load `target/wasm/<module>.wasm` with its draft `conformance/manifests/<module>.json`:
`memory_max` caps the memory (SPEC-4.2.4), `net.origins` limits `fetch_begin` (SPEC-5.2.8), and the
case may grant only capabilities the draft requests (SPEC-8.2.2). Call `vy_init(abi_minor, width,
height, scale)` with the case's logical size and scale, grant the case's `capabilities`, and give
`resources[i]` as resource id `i + 1` (SPEC-4.5.1) with the size the case states (SPEC-8.1.2). Run
the frames the module asks for (the one after `vy_init`, then those after `request_frame`, an event
that returned 1 or a resize, SPEC-6.2.1), deliver the next event, and so on until the events are
spent; an event's `after_frames` caps the frames run before it, and `frames` caps them all. `key_down`
43 is Tab: it moves the host's focus through the focusable nodes and becomes `FOCUS` events
(SPEC-10.3.1); a `pointer_down` moves focus to the node under it before the press. `fetch` lists
canned responses for `fetch_begin`, `fetch_done` delivers the oldest pending one.

**Deterministic host.** The clock is the number of completed frames × 16 ms (`now_ms`), `dt_ms` is
16, and 0 in the first frame and the first after `VISIBILITY` visible (SPEC-5.1.2). `random` is
xorshift64* from the seed `0x5EED5EED00000001`: per 8 bytes, `x ^= x >> 12; x ^= x << 25;
x ^= x >> 27`, then `x × 0x2545F4914F6CDD1D` written little-endian (SPEC-5.2.11). The clipboard
is in memory and starts empty: `clipboard_read` and `clipboard_write` serve it under SPEC-5.2.12,
and a `key_down` of C (6) or X (27) with Ctrl and without Alt, or with Meta, is a copy gesture: a
`clipboard_write` while the module handles that event succeeds without the `clipboard` capability
(SPEC-8.2.4). There is no navigation: `navigate` answers `E_DENIED`. Storage is in memory
with the draft's quota and starts with the case's `state`: each `{key, value}` is a key and its
value as the UTF-8 bytes of the text, each `{key, hex}` a key and its value as bytes written in
hexadecimal. `reinit` starts a new instance with the old instance's storage.

**Output of a case.**

- One PNG per case, `<name>.png`, the last frame rasterized at the physical size
  `round(width × scale) × round(height × scale)`, RGBA.
- For a case with `semantic`, the tree of the last frame as JSON, byte for byte in this form: `{`,
  `  "nodes": [`, one line per node in registration order,
  `    {"id": 1, "parent_id": 0, "role": 2, "role_name": "heading", "x": 24, "y": 24, "w": 752, "h": 32.5, "text": "…"}`,
  separated by `,`, then `  ]` and `}` and a final newline. Numbers are the shortest decimal that
  reads back as the same `f32`, without exponent (`24`, `32.5`); `role_name` is the role's name in
  appendix A; in `text`, `"` `\` and line feed, carriage return and tab are escaped as `\"` `\\`
  `\n` `\r` `\t`, other characters below U+0020 as `\u00xx`, everything else as is (UTF-8).

**Pass and fail.** A case passes when its image has the golden's size and at most 0.1 % of its
pixels differ from `conformance/golden/<name>.png`, a pixel differing when any of its four channels
does (SPEC-12.2.2), and, when the case names a tree, the JSON equals
`conformance/semantic/<semantic>.json` exactly. A case also fails when one of its frames is over
the 8 ms budget of SPEC-5.3.3, or when rasterizing its image stops at that budget, unless the case
scripts a `budget` event (SPEC-12.2.4). This project's host measures a frame in fuel, 8 000 000 a
frame: about one unit per wasm instruction, 32 per byte of text it shapes or of anything else it
copies for the page in an import, and 8 per byte a drawing call reads from the page or writes to
the display list; `vy-cli conformance --stats` prints the costliest frame of every case. Another client holds
the frames to its own measure of 8 ms. A page whose tree has `textbox` nodes must belong to
a draft that requests `ime` (SPEC-10.4.2). Shell cases (`shell = true`) compare the whole window
with this client's chrome; another client skips them or supplies its own goldens for them.
