# Vy – specifikation 1.0

Version 1.0-rc · 2026-12-30 · Status: ABI 1.0 fryst sedan M2 (SPEC-5.3.5 gäller: §5, bilaga A och C ändras inte inom 1.x; nya importer, event-typer och opkoder får nya nummer i 1.x, befintliga byts aldrig) · ABI 1.1 fryst sedan v0.4.0 (SPEC-D.1.2 gäller: bilaga D ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.2 fryst sedan v0.5.0 (SPEC-E.1.2 gäller: bilaga E ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.3 fryst sedan v0.6.0 (SPEC-F.1.2 gäller: bilaga F ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.4 fryst sedan v0.7.0 (SPEC-G.1.2 gäller: bilaga G ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.5 fryst sedan v0.8.0 (SPEC-H.1.2 gäller: bilaga H ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.6 fryst sedan v0.9.0 (SPEC-I.1.2 gäller: bilaga I ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.7 fryst sedan v0.9.0 (SPEC-J.1.2 gäller: bilaga J ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.8 fryst sedan v0.9.0 (SPEC-K.1.2 gäller: bilaga K ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.9 fryst sedan v0.9.0 (SPEC-L.1.2 gäller: bilaga L ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version) · ABI 1.10 fryst sedan v0.9.0 (SPEC-M.1.2 gäller: bilaga M ändras inte inom 1.x; det som kommer till får nya nummer i en senare minor-version)

Varje normativ mening har ett id på formen `SPEC-<avsnitt>.<del>.<löpnummer>`. Ett id ändras aldrig;
en mening som utgår behåller sitt id med texten *utgått*. Varje id ska refereras av minst ett test
(`tools/spec_trace.py` kontrollerar). Text utan id är förklarande.

Den fullständiga designbeskrivningen med motiveringar finns i det ursprungliga specdokumentet;
det här är den körbara delen.

---

## 1. Sammanfattning

Vy är en klient för ett nytt innehållsformat: sidor är WebAssembly-moduler som ritar sig själva via
ett minimalt värd-API, hämtas över HTTPS med adresser på formen `vy://värd/sökväg`, och körs i en
sandbox utan tillgång till något som manifestet inte uttryckligen begär.

- **[SPEC-1.1.1]** Klienten renderar aldrig HTML, CSS eller JavaScript.
- **[SPEC-1.1.2]** Produkten består av tre oberoende delar: innehållsformat, protokoll och klient; var och en kan bytas ut utan att de andra ändras.
- **[SPEC-1.1.3]** Mål för 1.0: kallstart under 100 ms vid cache-träff, typisk modul under 300 KB, 60 fps på referensmaskinen (§13).

## 2. Designprinciper

När två principer kolliderar vinner den med lägre nummer.

- **[SPEC-2.1.1]** Maskinen är den primära författaren: varje operation i ABI och format har exakt ett kanoniskt uttryck; inga alias.
- **[SPEC-2.1.2]** Verifiering före läsbarhet: typer i ABI:t, hash på moduler, signaturer på manifest och pixeltester på rendering är obligatoriska.
- **[SPEC-2.1.3]** Minimal yta: värd-API:t har högst 40 importer i 1.0; layout, komponenter och tillstånd lever i modulen.
- **[SPEC-2.1.4]** Ingen ambient auktoritet: en modul kan inte göra något den inte begärt i manifestet och fått beviljat.
- **[SPEC-2.1.5]** Determinism: samma modul, samma indata och samma fönsterstorlek ger samma display list byte för byte; tid och slump går alltid genom värden.
- **[SPEC-2.1.6]** Kompilera ner, aldrig tolka: klienten innehåller ingen tolk för något språk; sidor är färdigkompilerad WebAssembly.
- **[SPEC-2.1.7]** En `https://`-länk öppnas i systemets webbläsare; klienten renderar den aldrig.

## 3. Systemöversikt

Utgivaren signerar ett paket, transporten är vanlig HTTPS med cache per hash, klienten delar sig i en
huvudprocess som ritar och en sandboxad flikprocess per sida. De tre delarna delar inget utom
kontraktet: ABI 1.0, manifestet, capabilities och konformanssviten.

## 4. Innehållsformat

- **[SPEC-4.1.1]** Ett paket består av ett manifest, exakt en WebAssembly-modul och noll eller flera resurser.
- **[SPEC-4.1.2]** Paketets identitet är SHA-256 av manifestets kanoniska CBOR-kodning.
- **[SPEC-4.1.3]** Manifestet är CBOR i kanonisk kodning enligt RFC 8949 §4.2 och högst 64 KB.
- **[SPEC-4.1.4]** Modulen är WebAssembly core; komponentmodellen krävs inte i 1.0; okomprimerad storlek högst 8 MB.
- **[SPEC-4.1.5]** Resurser får vara PNG, WebP, AVIF, WOFF2 eller rådata; var och en högst 32 MB och totalt högst 192 MB.
- **[SPEC-4.2.1]** Modulen exporterar exakt de sex funktionerna i §5.1 med angivna signaturer, samt sitt linjära minne under namnet `memory`; inga andra funktionsexporter.
- **[SPEC-4.2.2]** Modulen importerar endast funktioner ur namnrymden `vy`.
- **[SPEC-4.2.3]** Modulen importerar inte WASI och använder inte trådar i 1.0.
- **[SPEC-4.2.4]** Modulens linjära minne får inte växa över manifestets `memory_max`.
- **[SPEC-4.2.5]** Modulen har ingen wasm-startfunktion; en modul med `start` avvisas av ABI-kontrollen eftersom den vore en ingång utanför de sex exporterna.
- **[SPEC-4.3.1]** Manifestet anger ABI-version som `"MAJOR.MINOR"`; en modul med okänd major-version avvisas före laddning.
- **[SPEC-4.3.2]** Minor-versioner är bakåtkompatibla: en 1.x-klient kör varje 1.y-modul där y ≤ x.
- **[SPEC-4.3.3]** En klient avvisar före laddning ett paket vars manifest anger en högre minor-version än klientens egen; den visar då sidans `fallback` som för en avvisad modul (SPEC-8.3.1) och, med eller utan `fallback`, vilken ABI-version sidan kräver och vilken klienten har. Det gäller ett manifest som klienten kan läsa: ett manifest med fält eller capabilities som klienten inte känner avvisas som ogiltigt (SPEC-8.1.2) innan versionen jämförs.
- **[SPEC-4.3.4]** En modul importerar bara funktioner som finns i den ABI-version manifestet anger; en modul som importerar en funktion ur en senare minor-version avvisas före laddning. Utan manifest prövas modulen mot klientens egen version, och `check-abi` skriver ut den lägsta version modulen kräver.

  Anmärkning, inte normativ: klienterna med ABI 1.0 (v0.3.0–v0.3.2) jämför bara major-versionen. En sida för
  en senare minor-version avvisar de först när modulen importerar något de inte känner (§5.2), och då
  visar de sidans `fallback`. Därför ligger varje tillägg i en senare minor-version bakom en ny import: ett
  nytt värde i ett gammalt anrop eller en ny händelse får en sådan klient att köra sidan fel i stället för
  att avvisa den, och SPEC-4.3.4 ser bara importer. Ett nytt fält i manifestet gör sidan ogiltig för varje
  äldre klient (SPEC-8.1.2), utan `fallback`.

- **[SPEC-4.4.1]** Paketet levereras som zstd-komprimerad tar-ström med medietypen `application/vy-package+zstd`.
- **[SPEC-4.5.1]** Resurser refereras med heltalsindex; index 0 är alltid modulen själv.

## 5. ABI

Alla typer är wasm-primitiver (`i32`, `i64`, `f32`). Strängar och buffertar skickas som `(ptr: i32, len: i32)`
i modulens linjära minne, UTF-8 utan nollterminering. Statuskoder: `0` = ok, negativt = fel enligt bilaga A.

### 5.1 Exporter

- **[SPEC-5.1.1]** `vy_init(abi_minor: i32, width: i32, height: i32, scale: f32) -> i32` anropas en gång efter att modulen laddats och verifierats.
- **[SPEC-5.1.2]** `vy_frame(dt_ms: i32) -> i32` anropas när värden vill ha en ny display list och returnerar antal opkoder skrivna; `dt_ms` är tiden i millisekunder sedan föregående `vy_frame` enligt värdens klocka, och 0 i det första anropet efter `vy_init` och i det första efter `VISIBILITY` synlig.
- **[SPEC-5.1.3]** `vy_event(kind: i32, a: i32, b: i32, c: i32, d: i32) -> i32` anropas vid input- eller systemhändelse och returnerar 1 om omritning begärs och 0 annars; ett annat värde behandlas som 1 och loggas av värden en gång per instans på nivå debug.
- **[SPEC-5.1.4]** `vy_resize(width: i32, height: i32, scale: f32)` anropas när fönstret ändrat storlek eller DPI.
- **[SPEC-5.1.5]** `vy_suspend() -> i32` anropas när fliken göms; modulen får skriva undan tillstånd via `state_put` under anropet.
- **[SPEC-5.1.6]** `vy_alloc(size: i32) -> i32` returnerar en pekare till `size` byte som värden får skriva till, eller 0 vid fel; bufferten är giltig tills det `vy_event` som bär den har returnerat, och vid 0 (eller en pekare utan plats i minnet) loggar värden och släpper händelsen utan att anropa `vy_event`.

### 5.2 Importer

- **[SPEC-5.2.1]** Livscykel: `abi_version() -> i32` (MAJOR × 100 + MINOR), `log(level: i32, ptr: i32, len: i32) -> i32` där `level` är 0 debug, 1 info, 2 warn, 3 error och ett annat värde loggas som 3, `request_frame()`, `exit(code: i32)`; varje import som kan misslyckas returnerar sin statuskod, och `request_frame` och `exit`, som inte kan misslyckas, returnerar inget.
- **[SPEC-5.2.2]** `request_frame()` är det enda sättet för modulen att begära ett `vy_frame`-anrop utanför händelser och fönsterändringar.
- **[SPEC-5.2.3]** Display list: `dl_begin() -> i32` (`E_DL_STATE` om en lista redan är öppen), `dl_end() -> i32`, `dl_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: i32) -> i32`, `dl_text(x: f32, y: f32, w: f32, style_id: i32, ptr: i32, len: i32) -> i64`, `dl_image(x: f32, y: f32, w: f32, h: f32, resource_id: i32, fit: i32) -> i32` (0 cover, 1 contain, 2 stretch), `dl_path(ptr: i32, len: i32, color: i32, stroke_w: f32) -> i32`, `dl_clip_push(x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32` (klipper till en rektangel med hörnradie `radius`; 0 är en vanlig rektangel), `dl_clip_pop() -> i32`.
- **[SPEC-5.2.4]** `dl_text` returnerar layoutens bredd × 100 i de höga 32 bitarna och höjd × 100 i de låga, i logiska pixlar och packat som `text_measure`; ett fel är en negativ `i64`.
- **[SPEC-5.2.5]** Text: `text_style(font_resource_id: i32, size_px: f32, weight: i32, color: i32) -> i32` där `weight` är 1–1000 som i CSS (400 normal, 700 fet), ett värde utanför klampas till intervallet och värden ritar med det snitt vars vikt ligger närmast den begärda, vid lika avstånd det tyngre, `text_measure(style_id: i32, max_w: f32, ptr: i32, len: i32) -> i64` (bredd × 100 i de höga 32 bitarna, höjd × 100 i de låga), `text_caret(style_id: i32, ptr: i32, len: i32, byte_offset: i32) -> i64` (x × 100 i de höga, y × 100 i de låga); varje halva i ett packat `i64` är högst 2³¹ − 1, så värdet är aldrig negativt, och ett fel returneras som statuskoden teckenutvidgad till `i64`, alltså negativt.
- **[SPEC-5.2.6]** Input: `key_down(code: i32) -> i32` är 1 från `KEY_DOWN` till `KEY_UP` för koden och nollställs av värden vid `VISIBILITY` dold och vid fokusförlust; `ime_begin(x: f32, y: f32, w: f32, h: f32) -> i32` och `ime_end() -> i32` (kräver capability `ime`); `pointer_get` har utgått: pekarens läge, knappar och modifierare levereras enbart via events.
- **[SPEC-5.2.7]** Nätverk (capability `net`): `fetch_begin(method: i32, url_ptr: i32, url_len: i32, body_ptr: i32, body_len: i32) -> i32` returnerar ett `req_id` eller `E_RATE` när 64 anrop redan är öppna, där `method` är 0 GET, 1 POST, 2 PUT eller 3 DELETE och ett annat värde ger `E_ARG` utan nätverksanrop, `fetch_poll(req_id: i32) -> i32` returnerar 0 medan svaret är på väg, 1 när `FETCH_DONE` levererats och kroppen kan läsas och annars en negativ kod, `fetch_read(req_id: i32, dst_ptr: i32, max: i32) -> i32`, `fetch_cancel(req_id: i32) -> i32`; värden buffrar hela svarskroppen (högst 64 MB, annars `E_TOO_LARGE` och ingen kropp) innan `FETCH_DONE` levereras, som bär HTTP-statusen i `b` eller en negativ kod ur bilaga A; `fetch_read` kopierar ur den buffrade kroppen i ordning och returnerar 0 först vid dess slut, och värden håller kroppen tills `fetch_read` returnerat 0 eller `fetch_cancel` anropats, som båda frigör den och stänger anropet.
- **[SPEC-5.2.8]** `fetch_begin` mot en origin som inte står i manifestets `net`-lista returnerar `E_ORIGIN` utan nätverksanrop.
- **[SPEC-5.2.9]** Lagring (capability `storage`): `state_put(key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32) -> i32`, `state_get(key_ptr: i32, key_len: i32, dst_ptr: i32, max: i32) -> i32` returnerar värdets hela längd (även över `max`) och `E_RESOURCE` för en nyckel som saknas, `state_delete(key_ptr: i32, key_len: i32) -> i32`; nyckelrymd per origin, högst 16 MB.
- **[SPEC-5.2.10]** Navigering: `navigate(url_ptr: i32, url_len: i32, replace: i32) -> i32` accepterar endast `vy://` och `https://` (annars `E_ARG`) och returnerar `E_DENIED` i en värd utan navigering (headless); `link_register(id: i32, x: f32, y: f32, w: f32, h: f32, url_ptr: i32, url_len: i32) -> i32` registrerar en länk för den pågående framen: länklistan nollställs vid `dl_begin`, och samma `id` i samma frame ersätter den tidigare registreringen.
- **[SPEC-5.2.11]** Tid och slump: `now_ms() -> i64` är monoton med 1 ms upplösning utan capability `hires_time` och 10 µs med; `random(dst_ptr: i32, len: i32) -> i32` fylls av värdens CSPRNG i klienten och av en seedad deterministisk PRNG i headless- och konformansläge.
- **[SPEC-5.2.12]** Urklipp (capability `clipboard`): `clipboard_read(dst_ptr: i32, max: i32) -> i32` kräver en användargest (pekartryck eller -släpp, tangent eller textinmatning) inom 1 s enligt värdens klocka, annars `E_GESTURE`; med `max` = 0 returnerar den urklippets längd i byte utan att kopiera, annars kopierar den hela urklippet till `dst` och returnerar antalet byte, eller `E_ARG` utan kopia när det inte ryms i `max`; `clipboard_write(ptr: i32, len: i32) -> i32` ersätter urklippet.
- **[SPEC-5.2.13]** Semantik: `sem_node(id: i32, parent_id: i32, role: i32, x: f32, y: f32, w: f32, h: f32, ptr: i32, len: i32) -> i32` med roller enligt bilaga A; ett `id` som redan registrerats i samma frame ger `E_ARG` och noden ignoreras.

### 5.3 Regler för alla anrop

- **[SPEC-5.3.1]** Ett anrop till en import utan beviljad capability returnerar `E_DENIED`, loggas, och avslutar inte modulen.
- **[SPEC-5.3.2]** `dl_*`-anrop utanför `dl_begin`/`dl_end` returnerar `E_DL_STATE` och ignoreras.
- **[SPEC-5.3.3]** `vy_frame` har en budget på 8 ms logisk tid; första överskridandet ger `KIND_BUDGET` med `c = 0` (varning), det andra i rad ger `KIND_BUDGET` med `c = 1` och därefter ett tvingande `vy_suspend`. Värdens eget arbete i importer (textformning, kopiering) debiteras samma budget; avkodning av paketets resurser debiteras inte. Värdens rasterisering av framens display list är bunden av samma budget, räknad i ritade pixlar: överskrids den ritas resten av listan inte, och överskridandet räknas och levereras som `KIND_BUDGET` på samma sätt som ett i `vy_frame`.
- **[SPEC-5.3.4]** Värden anropar aldrig modulen utanför de sex exporterna; asynkrona svar levereras genom `vy_event`.
- **[SPEC-5.3.5]** ABI 1.0 fryses vid release; befintliga signaturer ändras aldrig inom 1.x.

## 6. Renderingsmodell

- **[SPEC-6.1.1]** Modulen ritar aldrig pixlar; den beskriver en display list som värden rasteriserar.
- **[SPEC-6.1.2]** Display listen är immediate mode och byggs om vid varje `vy_frame`.
- **[SPEC-6.1.3]** Opkoder ritas i ordning; senare över tidigare; ingen z-index.
- **[SPEC-6.1.4]** Klippstacken har högst djup 32; `dl_clip_pop` utan matchande push returnerar `E_DL_CLIP`.
- **[SPEC-6.1.5]** Färg är `i32` tolkad som `0xRRGGBBAA` i sRGB.
- **[SPEC-6.1.6]** Högst 65 536 opkoder per frame; överskott ignoreras och loggas med `E_DL_FULL`.
- **[SPEC-6.2.1]** Värden anropar `vy_frame` endast efter `vy_init`, efter `request_frame`, efter ett `vy_event` som returnerade 1, eller efter fönsterändring, och aldrig medan fliken är dold utan capability `persist_frame`, oavsett vad modulen begärt; en begäran gjord dold kvarstår tills fliken syns igen.
- **[SPEC-6.2.2]** En stillastående sida förbrukar 0 CPU-tid i modulen.
- **[SPEC-6.3.1]** Alla koordinater är logiska pixlar; `scale` anger förhållandet till fysiska pixlar.
- **[SPEC-6.4.1]** Textformning och typsnittsrendering sker i värden; modulen ser aldrig glyfer.
- **[SPEC-6.4.2]** Värden tillhandahåller fem inbyggda typsnittsroller som resurs-id: −1 `sans`, −2 `serif`, −3 `mono`, −4 `ui`, −5 `emoji`; inget annat negativt id är ett typsnitt.
- **[SPEC-6.4.3]** `dl_text` och `text_measure` radbryter vid `w` när `w > 0` och radbryter inte alls när `w ≤ 0`; `dl_text` returnerar bredd och höjd så att modulen kan placera nästa element.
- **[SPEC-6.5.1]** Bilder avkodas lat vid första `dl_image` och cachas per paket; högst 8192 × 8192 px, och en bild vars avkodade storlek avviker från manifestets `w`/`h` ger `E_RESOURCE`; avkodningen är bunden av manifestet, och av SPEC-9.3.11 för en bild som avkodas igen, och debiteras inte frame-budgeten (från M3 avkodas den utanför UI-tråden).

## 7. Protokoll

- **[SPEC-7.1.1]** En `vy://värd[:port]/sökväg[?fråga]`-adress översätts till `GET https://värd[:port]/sökväg[?fråga]` med `Accept: application/vy-package+zstd, application/vy-manifest+cbor`.
- **[SPEC-7.1.2]** Fragment (`#`) är inte tillåtna i `vy://`-adresser.
- **[SPEC-7.1.3]** `vy://` kräver TLS; `localhost` är enda undantaget.
- **[SPEC-7.2.1]** Ett svar är antingen hela paketet (`application/vy-package+zstd`) eller bara manifestet (`application/vy-manifest+cbor`) med adresser till modul och resurser.
- **[SPEC-7.2.2]** Ett svar med annan medietyp renderas aldrig; klienten visar en felvy med möjlighet att öppna adressen externt.
- **[SPEC-7.2.3]** En server får servera en webbvisning av sina egna sidor för vanliga webbläsare, på en egen adress per sida som är skild från sidans adress, där en webbläsare får textreserven. Webbvisningen är inte en Vy-klient: den tar sidan bara ur sin egen adress, kör bara paket från sin egen origin och säger att sidan körs i webbvisningens läge. Webbvisningens läge är inte begränsat läge (SPEC-7.4.3): webbvisningen beviljar ingen capability utom `net` och `ime` som SPEC-7.2.6 säger, `identity` som SPEC-7.2.7 säger och `storage` som SPEC-7.2.8 säger, och en sida som begär `identity` och inte får den körs utan den (`id_sign` svarar `E_DENIED`). En sida som begär `messaging`, eller `net` till en annan origin än webbvisningens egen, körs inte i webbvisningen, och dess adress där säger att sidan behöver VyberWeb. Servern avgör vilken origin som är webbvisningens egen efter det namn och den port som den är inställd att ha; når en webbläsare sajten under ett annat namn körs sidan ändå, utan `net` (SPEC-7.2.6).
- **[SPEC-7.2.4]** Webbvisningen (SPEC-7.2.3) låser musen för en sida med webbläsarens egen muslåsning och gör det som bilaga E säger att en klient gör det: sidan hålls till SPEC-E.2.1–E.2.6 som i klienten, och innan webbvisningen ber webbläsaren om låset prövar den själv det som SPEC-E.2.7 säger att fönstrets process prövar – ett tryck som den har lämnat till sidan inom 1 s och efter det senaste släppet med `b` 1 eller 2, att fliken visas och att dokumentet har fokus. Vägrar prövningen eller webbläsaren får sidan `b = 3`, och där webbläsaren inte kan låsa musen alls `b = 4`. Ett tryck som sidan inte har svarat på än räknas också efter sekunden, för en upptagen sida får det senare än det gjordes; ett släpp inom sekunden hör till trycket och räknas som det tills sidan har svarat på det, för en knapp gör det den säger när den släpps. På en pekskärm där webbvisningen ritar sin handkontroll ger den själv låset, och då gäller SPEC-7.2.10 i stället för det som den här meningen säger om webbläsarens lås, om rörelsen och om raden. Escape är webbläsarens, och i helskärm webbvisningens (SPEC-7.2.15): den släpper låset, varken tangenten eller dess släpp når sidan, och sidan får `b = 1`, eller `b = 2` när webbläsaren släpper låset medan fliken är dold eller dokumentet saknar fokus (SPEC-E.2.4). Rörelsen under låset är webbläsarens `movementX` och `movementY`, i CSS-pixlar, så att en enhet är ungefär en logisk pixel (SPEC-11.3.5). Medan musen är låst säger raden ovanför sidan, där sidan inte kan rita, att musen är låst och att Escape släpper den (SPEC-E.2.5). En tangent med Ctrl går till sidan som SPEC-F.3.1 och SPEC-11.3.7 säger, med Ctrl+M som den tangent som tystar sidan; de tangenter som webbläsaren aldrig lämnar till en sida, bland dem Ctrl+W, Ctrl+T och Ctrl+N, gör den vad den vill med också medan musen är låst, utom i helskärm, dit webbvisningen därför går när musen låses (SPEC-7.2.15). I stället för det andra trycket på Ctrl+W ber webbvisningen webbläsaren att fråga innan sidan lämnas (`beforeunload`) medan musen är låst och medan en Ctrl är nere på en sida som har haft musen låst sedan den laddades (SPEC-11.3.7), men under det egna låset (SPEC-7.2.10) bara när en tangent har tryckts sedan det gavs; annars frågas ingenting.
- **[SPEC-7.2.5]** Webbvisningen (SPEC-7.2.3) spelar en sidas ljud som bilaga F säger att en klient gör det: sidan hålls till SPEC-F.2.1–F.2.7 som i klienten, dess ljud och spelningar prövas igen och blandas av klientens egen blandning (SPEC-F.2.9, SPEC-11.3.6), och webbläsarens Web Audio spelar blandningen, som startas först vid ett tryck i sidan. Sidan hörs bara medan fliken visas och dokumentet har fokus; annars tystnar allt den spelar och fortsätter aldrig (SPEC-F.2.6). Där webbläsaren inte spelar blandningen går spelningarna efter webbläsarens klocka (SPEC-F.2.8). Medan något av sidan låter, en och en halv sekund efter det och så länge den är tystad står en knapp i raden ovanför sidan, där sidan inte kan rita, som säger det och som tystar sidan eller låter den höras igen; Ctrl+M gör detsamma (SPEC-F.2.8).
- **[SPEC-7.2.6]** Webbvisningen beviljar `net` bara när fyra saker gäller: varje origin i sidans `net`-begäran är webbvisningens egen, det schema, den värd och den port som den själv laddades från; den origin är en som en sida i klienten får nå, `https://` eller `http://` till loopback (SPEC-7.1.3); sidans signatur stämmer under en nyckel i sajtens nyckelfil (SPEC-7.4.1); och namnet i webbvisningens adress är ett enda led av bokstäverna `A`–`Z` och `a`–`z`, siffror, `-`, `_` och `.`, och inte `.` eller `..`. Då beviljas den bara för anrop till sidans egna rum: webbvisningens origin, `/_vy/room/<sida>/` och ett led av högst 16 små bokstäver `a`–`z`, där `<sida>` är det namnet; och medan sidan får fråga efter `identity` (SPEC-7.2.7) också till webbvisningens origin och `/_vy/id/nonce`, och till webbvisningens origin, `/_vy/keep/<sida>/` och ett sådant led. En sida som inte får `net` körs utan den, och `fetch_begin` svarar `E_DENIED`. Ett anrop till en annan origin får `E_ORIGIN` som i klienten (SPEC-5.2.8); ett annat anrop till webbvisningens egen origin görs inte, och sidan får `FETCH_DONE` med `b = E_DENIED`. Anropen görs utan kakor och utan `Referer` och inte ur webbläsarens cache; ett svar som omdirigerar följs inte, och ett anrop vars svar och kropp inte är framme efter 30 sekunder ges upp, som i Vy:s klient; båda ger `E_NET`, och gränserna i SPEC-5.2.7 och SPEC-9.3.1 gäller som i klienten. `ime` beviljas när sidan begär den, som klientens standardpolicy beviljar den (SPEC-8.2.3), och en sådan sida får som `TEXT_INPUT` det tecken som en tangent ger i webbläsaren, när det är ett enda tecken som inte är ett styrtecken och tangenten trycks utan Ctrl, Alt och Meta medan canvasen har tangentbordet: ingen sammansättning, inget tangentbord på skärmen och ingen inklistring.
- **[SPEC-7.2.7]** Webbvisningen beviljar `identity` bara på en sajt som är sin egen ID-tjänst och säger det i webbvisningens sida, nådd under det namn tjänsten signerar som, för en sida som får `net` enligt SPEC-7.2.6, och bara när webbläsaren är kopplad till användarens konto där. Användaren loggar in på tjänstens egen inloggningssida, som webbvisningen skickar webbläsaren till och som skickar den tillbaka; där kopplas webbläsaren med en passnyckel (SPEC-7.2.11) eller genom VyberWeb. Webbläsaren gör en Ed25519-nyckel med sin WebCrypto som inte går att läsa ut och sparar den i sajtens IndexedDB. Genom VyberWeb ber den tjänsten om en kod på åtta tecken, som gäller fem minuter och en gång; användaren godkänner koden i VyberWeb på sajtens sida `koppla` med ett intyg (SPEC-G.2.4) över en nonce från tjänsten, sedan sidan har visat hur länge sedan koden gjordes och om den begärdes från samma nätverk som VyberWeb är på nu, och tjänsten ger sedan webbläsaren webbcertifikat: `VYC1` (SPEC-G.2.4) för webbläsarens nyckel och kontot, från en egen utfärdare med en egen nyckel och värden `webb.` följt av tjänstens värd, som gäller ett dygn åt gången och förnyas högst 30 dagar från godkännandet. Ett konto har högst fem kopplade webbläsare, och en sjätte tar den äldstas plats. Användaren tar bort en koppling i VyberWeb på sidan `koppla` eller i en webbläsare, och ett nytt lösenord tar bort kontots alla kopplingar; en borttagen koppling gäller inte längre för något, inte heller för det webbläsaren redan har öppnat hos sajten, som en session för det en sida sparar under kontot. Webbvisningen tar aldrig emot ett lösenord till Vy-ID och har aldrig identitetens nyckel. Den frågar som SPEC-G.2.1 och SPEC-G.2.5 säger, i sin rad ovanför sidan, där sidan inte kan rita, och släpper först musens lås för sidan med `b = 2` (SPEC-E.2.4); medan frågan står får ingen sida musen låst, och ett lås som webbläsaren ger då släpps genast och sidan får `b = 3`. Ett ja räknas som SPEC-11.3.8 säger, också först när pekaren har flyttats om frågan kom under den, och gäller tills kopplingen tas bort. Ett nej gäller besöket och sparas inte, till skillnad från SPEC-G.2.1. En sida kan därför se om webbläsaren är kopplad: utan koppling svarar `id_sign` genast `E_DENIED`, med koppling ställs frågan eller krävs ett tryck (`E_GESTURE`). Intyget görs med webbläsarens nyckel och webbcertifikatet, för `vy://` och tjänstens värd. Tjänsten godtar ett webbcertifikat bara för sin egen origin och bara medan kopplingen finns, och aldrig för att koppla, lista eller ta bort en webbläsare; en server som inte själv har lagt till webbutfärdaren bland de tjänster den litar på vägrar det, och plånboken godtar det aldrig för Brev (SPEC-9.5.6). Webbutfärdarens nyckel gör sajten själv vid första starten och sparar bland tjänstens filer, om den som driver sajten inte har gett en; en sajt som inte har någon kopplar ingen webbläsare, och webbvisningen kör då sidan utan `identity`. En sajt som tar en annan ID-tjänsts konton i stället för egna, en tjänst vars värd och nyckel den som driver sajten har skrivit in, räknas här som sin egen ID-tjänst under sajtens eget namn: användaren loggar in med ett pass från den andra tjänsten (SPEC-7.2.12), eller godkänner koden på den här sajtens sida `koppla` med ett intyg från den, webbcertifikatet är sajtens eget och gäller bara där, och ett nytt lösenord eller ett borttaget konto hos den andra tjänsten avslutar inte kopplingen, som tar slut senast 30 dagar från godkännandet, eller när sajten tar en annan tjänst eller en annan nyckel för den.
- **[SPEC-7.2.8]** Webbvisningen beviljar `storage` när sidan begär den, sidans signatur stämmer under en nyckel i sajtens nyckelfil (SPEC-7.4.1) och webbläsaren har en IndexedDB att spara i för sajten; annars körs sidan utan den, och `state_put`, `state_get` och `state_delete` svarar `E_DENIED`. Sidan får det manifestet begär, högst 1 MB, det klientens standardpolicy beviljar utan fråga (SPEC-8.2.3), och hålls till SPEC-5.2.9 och SPEC-9.3.2 som i klienten. Det en sida sparar hör till webbvisningens origin (SPEC-9.5.1): sajtens sidor har samma lagring i en webbläsare, en annan sajt har sin egen, och klientens lagring är en annan. Webbvisningen läser det innan sidan startar och skriver det sidan har ändrat genast, eller inom en sekund efter den förra skrivningen, och när fliken göms eller lämnas eller sidan stoppas; en skrivning som webbläsaren inte tar emot görs om; en nyckel som en annan flik har skrivit under tiden och som sidan inte har ändrat står kvar. Det finns bara i den webbläsaren, aldrig hos sajten, tills användaren rensar sajtens data eller webbläsaren gör det. Raden ovanför sidan säger att sidan sparar, att den inte gör det, eller att webbläsaren inte tar emot det (SPEC-7.2.3).
- **[SPEC-7.2.9]** Webbvisningen (SPEC-7.2.3) läser användarens handkontroll med webbläsarens Gamepad API och ger en sida med ABI 1.9 eller senare dess läge som SPEC-L.33 säger att en klient gör det, med måtten för spakar, avtryckare och steg i SPEC-11.3.14. Den läser högst fyra, bara dem som webbläsaren själv säger har standardlayouten, och bara medan fliken visas, dokumentet har fokus och raden inte frågar användaren något; annars är läget vila, och regeln om den första knappen (SPEC-L.33.3) gäller på nytt.
- **[SPEC-7.2.10]** Rör användaren en pekskärm får webbvisningen själv rita en handkontroll i sitt eget lager ovanpå sidan, där sidan inte kan rita och inte får veta vad som rörs: en spak där vänster tumme läggs, de fjorton knapparna i SPEC-L.33 och en yta där höger tumme drar blicken. Har manifestet `touch` (SPEC-8.1.2) ritas bara de knappar det nämner, var och en där den alltid står och med sidans text, och spaken och blicken bara när sidan inte har valt bort dem; en knapp som inte ritas går inte att trycka. Den ritas för en sida med ABI 1.9 eller senare, antingen medan sidan har musen låst eller när användaren har slagit på den, och användaren kan alltid slå av den. Webbvisningen svarar då själv på sidans begäran om muslåset i webbläsarens ställe, sedan samma prövning som i SPEC-7.2.4: sidan får `POINTER_LOCK` med `a = 1`, dragen över ytan som `POINTER_DELTA`, 2,6 enheter för varje CSS-pixel fingret går, och ett kort tryck där som ett klick: mitt i sidan som ett klick med en låst mus (SPEC-E.2.3), eller där fingret var för en sida vars manifest säger `taps` i `touch` (SPEC-8.1.2). En egen knapp i lagrets hörn, som alltid står framme så länge låset gäller, också över raden, släpper låset som Escape gör (`b = 1`): kontrollen och den knappen är det som SPEC-E.2.5 kräver där. Ett fönster som tappar fokus, en flik som döljs och ett tryck med en mus släpper det med `b = 2`, och efter ett tryck med en mus eller en tangent utan det låset är låset webbläsarens (SPEC-7.2.4). Kontrollens läge går till sidan som i SPEC-7.2.9, och den är användarens från den första beröringen av den (SPEC-L.33.3). Från det första låset, och på en enhet som bara har pekskärm tidigast fyra sekunder efter att en sida som ritar med 3D-lagret har startat, får raden ovanför sidan (SPEC-7.2.3) ligga dold bakom knappen, också i sidans menyer där kontrollen inte ritas, tills användaren tar en mus eller en tangent eller slår av kontrollen; det som raden måste säga (SPEC-7.2.5) står då framme i hörnet eller tar fram raden, och en fråga och en kod (SPEC-7.2.7) tar alltid fram den, så hög att alla dess ord syns. Ett finger flyttar sig genom luften: har ett finger tryckt i raden, eller närmare den än 60 CSS-pixlar, de senaste tre sekunderna innan frågan kom räknas ett ja (SPEC-11.3.8) först efter ett tryck minst 60 CSS-pixlar från varje sådant ställe; ligger det trycket utanför raden räknas tiden om, och raden säger under tiden att användaren ska trycka på ett annat ställe först.
- **[SPEC-7.2.11]** En ID-tjänst med webbutfärdare kan låta ett konto öppnas i en webbläsare med en passnyckel (WebAuthn), på sin inloggningssida och ingen annanstans: för namnet i tjänstens värd utan port, för ES256 eller RS256, sparad i användarens enhet, och bara när enheten har känt igen användaren. Inget lösenord till Vy-ID skrivs i en webbläsare. Ett nytt konto får namnet reserverat för webbläsarens nyckel i fem minuter medan passnyckeln görs, och öppnas av passnyckeln ensam tills användaren har gett det något annat. Vid inloggningen signerar passnyckeln en nonce från tjänsten följd av webbläsarens nyckel, och webbläsarens nyckel begäran, så att svaret gäller en gång och bara för den webbläsaren; tjänsten prövar signaturen, att ändamålet är inloggning, att webbläsaren säger tjänstens egen origin och inte att sidan låg i en annan sajts, att namnet är rätt, att användaren var där och kändes igen, och att en räknare som räknar har räknat vidare. Då är webbläsaren kopplad som i SPEC-7.2.7. Ett konto har högst tio passnycklar. Lägga till en, ta bort en och ta bort kontot går bara från en webbläsare som har loggat in under den senaste minuten, eller under de senaste tio för ett konto som inte har någon passnyckel än. En passnyckel som är yngre än ett dygn tar inte bort en som är äldre än den själv, och inte ett konto som klienten också har, om det inte är den som kontot gjordes med. Den som har kontot i klienten tar bort alla dess passnycklar och kopplade webbläsare därifrån, med identitetens eget intyg, hur gamla de än är. Den som kom in med en borttagen passnyckel är utloggad, och den sista vägen in i ett konto går inte att ta bort; ett konto från VyberWeb får sin första passnyckel från en webbläsare som är kopplad därifrån. Behövs en ny inloggning för något på kontots sida är det med en av det kontots passnycklar, och varje begäran därifrån säger vilket konto sidan visar: tjänsten gör inget med ett annat som har loggat in i webbläsaren under tiden. Ett webbcertifikat är ingen identitet för den som publicerar: en webbläsare gör nycklar och godkänner assistenter bara efter en lika färsk inloggning. Ett nytt lösenord tar bort kontots passnycklar med kopplingarna, och varje session, publiceringsnyckel och assistent. Kontots sida i webbläsaren visar passnycklarna och de kopplade webbläsarna, och därifrån loggas en annan webbläsare ut.
- **[SPEC-7.2.12]** En sajt som tar en annan ID-tjänsts konton (SPEC-7.2.7) loggar in en webbläsare med ett pass, utan att användaren skriver något. Webbvisningen på sajten gör webbläsarens nyckel, ber sin sajt om en kod och skickar webbläsaren till tjänstens inloggningssida med sajtens värd, koden och sidans sökväg. Är användaren inloggad där frågar tjänstens sida en gång för varje sajt, webbläsare och konto om sajten ska få veta vem hen är, och ett ja räknas först när frågan har synts i 0,7 s i ett fönster som används, räknat om från början när fönstret döljs eller tappar fokus; annars loggar hen in först. Ett nej lämnar användaren på tjänstens sida. Efter ett ja ger tjänsten passet, och sidan skickar webbläsaren tillbaka till webbvisningen på den värd frågan nämnde, över `https://` utom på samma dator, med passet efter adressens `#`, som ingen server får i en begäran och som webbvisningen tar bort ur adressen innan sidan startar. Passet är tjänstens signatur med identitetsutfärdarens nyckel över kontot, dess namn, sajtens värd, koden och tiden. Det gäller i 120 s, en gång, för den sajten och för den kod som den sajten har gett webbläsarens nyckel, så att det inte kopplar någon annan webbläsare; det är inget intyg och inget certifikat, och ingen tjänst tar det som ett. Sajten kopplar sedan webbläsaren i 30 dagar med sin egen webbutfärdare, och ett ja hos tjänsten är också ett ja till att sajtens sidor får `identity` där. En server som `vy-dev host` startar tar kontona hos `www.vyber.se` när den som driver den inte har sagt något annat.
- **[SPEC-7.2.13]** En sajt som tar emot användares sidor får visa dem i webbvisningen (SPEC-7.2.3) på sajtens egen värd, under `/~`, kontots etikett, `/` och sidans namn, utöver på kontots egen värd eller i stället för där. En sådan sida är inte en av sajtens: webbvisningen läser den, dess blobbar och dess nyckelfil bara under kontots plats, prövar signaturen mot kontots nyckel och aldrig mot sajtens, ger den varken `net` eller `identity`, vad den än begär, och ger den ett eget lager för `storage` per konto, skilt från sajtens och från varje annat kontos (SPEC-9.5.1). Raden ovanför sidan, där sidan inte kan rita, säger vilket konto som har publicerat den och leder till sidans text, där webbplatsen säger att den inte har granskat den och där den går att anmäla. Har kontot ingen värd i DNS nämner sajten ingen `vy://`-adress för sidan.
- **[SPEC-7.2.14]** Ett konto som en webbläsare är inloggad på (SPEC-7.2.11) tas in i klienten med en kod: kontots sida visar en kod på åtta tecken, för en webbläsare med en lika färsk inloggning som där, och användaren skriver kontots namn, `+` och koden som namn i klientens egen inloggning och väljer ett lösenord där. Klienten gör kontots identitet som för ett nytt konto, och tjänsten ger den till kontot med koden. Koden gäller tio minuter, en gång, för det kontot, så länge webbläsaren är inloggad och kontots lösenord är detsamma, och en adress som har gissat fel tio gånger får vänta. Har kontot redan ett lösenord ges den bara efter en inloggning med en passnyckel som har varit kontots i ett dygn, eller som kontot gjordes med, aldrig till en webbläsare som är kopplad med en kod från klienten. Kontot är detsamma, med samma nummer och passnycklar, och öppnas sedan med lösenordet i klienten eller med en passnyckel i webbläsaren. Hade kontot redan ett lösenord är det bytt, och identiteten med det: den förra gäller inte längre, och varje annan webbläsare är utloggad. Lösenordet skrivs aldrig i en webbläsare.
- **[SPEC-7.2.15]** Helskärm i webbvisningen slår användaren på och av med en knapp i webbvisningens egen yta eller med webbläsarens F11, och ingen sida har något sätt att be om den. I en webbläsare som kan lämna ut tangenterna W, T och N går webbvisningen dit också själv när webbläsaren låser musen för en av sajtens egna sidor, på samma tryck av användaren som låset prövades mot (SPEC-7.2.4), eftersom Ctrl+W annars stänger spelet; aldrig så för en sida under ett konto, som någon annan än sajten har gjort. På en Mac, där Cmd+W stänger fliken och webbläsaren behåller den, går webbvisningen aldrig dit själv. Lämnar användaren helskärmen på en sida går webbvisningen inte dit själv igen på den sidan, inte heller vid nästa besök, förrän användaren har gått dit med knappen eller med F11; att webbläsaren själv lämnar den, för sin egen fråga eller när en annan flik visas, räknas inte som användarens val. Sidan får i helskärm hela skärmen, och raden ovanför sidan (SPEC-7.2.3) ligger dold bakom en egen knapp i hörnet, som alltid syns när musen inte är låst och som tar fram raden och döljer den igen. Raden kommer fram av sig själv när den frågar användaren något (SPEC-7.2.7) och när sidan inte kan visas eller har stannat; medan något av sidan låter står knappen som säger det och tystar (SPEC-7.2.5) i hörnet. Medan musen är låst i helskärm står överst, där sidan inte kan rita, sajtens värd, att musen är låst och att Escape släpper den (SPEC-E.2.5), och att sidan hörs eller är tystad. Webbvisningen ber webbläsaren om tangenten Escape i en helskärm som den själv gick till, på användarens knapp eller när musen låstes: Escape släpper då muslåset som SPEC-E.2.4 säger utan att lämna helskärmen, går till sidan när musen inte är låst, och lämnar helskärmen när den hålls ned, som webbläsaren själv avgör och som raden överst säger medan musen är låst. Där ber den också om W, T och N, med musen låst eller inte, så att de med Ctrl inte stänger eller öppnar en flik: medan musen är låst går de till sidan (SPEC-F.3.1), annars gör de ingenting. Medan raden frågar användaren något är W, T och N webbläsarens igen, och när sidan har stannat är alla det. Den helskärm som webbläsaren själv går till med F11 lämnar inte ut några tangenter; där ber webbvisningen om hela skärmen för sidan vid användarens nästa tryck, också för en sida under ett konto, för dit har användaren gått själv, tills användaren har lämnat den. Den ber aldrig om en tangent som leder till ett annat fönster, och en webbläsare som inte lämnar ut tangenter behåller dem alla.
- **[SPEC-7.3.1]** Moduler och resurser cachas per SHA-256, inte per URL; en post med matchande hash hämtas aldrig om.
- **[SPEC-7.3.2]** Manifestet hämtas med vanlig HTTP-cache (`ETag`, `max-age`).
- **[SPEC-7.3.3]** Webbvisningen hämtar sidans manifest (SPEC-7.2.1) och sedan modulen och resurserna var för sig ur sin egen origin på `/_vy/<64 hex>`, också när manifestet ger ett annat `url`; webbläsarens egen cache behåller dem mellan besök och mellan sidans versioner (SPEC-7.3.1). En del som inte kommer eller inte är det manifestet säger (SPEC-9.4.1) hämtas igen, den senare förbi cachen. Sidan startar när modulen och resurserna före manifestets `later` (SPEC-8.1.2) är här; resten hämtas medan den körs (SPEC-M.4.3).
- **[SPEC-7.4.1]** Manifestet bär en Ed25519-signatur över sin kanoniska CBOR-kodning utan `sig`-fältet.
- **[SPEC-7.4.2]** Utgivarens publika nyckel publiceras i DNS TXT `_vy.<värd>`, eller i en delegering från värdens zon (SPEC-7.4.9), och på `https://<värd>/.well-known/vy-key`; båda måste stämma vid första besök.
- **[SPEC-7.4.3]** En sida utan giltig signatur körs i begränsat läge där inga capabilities beviljas, med de enda undantag som SPEC-7.4.7 och SPEC-7.4.8 ger; de capabilities sidan begär visas i adressfältet, men användaren kan inte bevilja dem.
- **[SPEC-7.4.4]** Nyckelrotation sker genom att ett manifest signerat med den gamla nyckeln anger det nya nyckel-id:t i `next_key_id`; den nya nyckeln hämtas då från `/.well-known/vy-key` och godtas för origin, och ingen annan väg ger en okänd nyckel förtroende.
- **[SPEC-7.4.5]** TXT-posten vid `_vy.<värd>` har formen `v=vy1; k=<nyckel>`, där `<nyckel>` är den publika nyckeln som 64 gemena hextecken som i `/.well-known/vy-key`, en post per nyckel; vid första besök litar klienten bara på nycklar som står både i `/.well-known/vy-key` och i TXT-posterna, eller, för en värd utan post, i en delegering från värdens zon (SPEC-7.4.9), och saknad post, avvikelse eller ett uppslag som misslyckas ger annars begränsat läge (SPEC-7.4.3) utan pinnad nyckel och med orsaken angiven så att klienten kan visa den. `localhost` (även `127.0.0.1` och `[::1]`) har inget DNS och är undantaget, som i SPEC-7.1.3; en origin med pinnad nyckel frågar aldrig DNS igen – rotation enligt SPEC-7.4.4 är enda vägen till en ny nyckel.
- **[SPEC-7.4.6]** När ett manifest signerat med en nyckel som godtagits genom rotation (SPEC-7.4.4) har verifierats upphör alla nycklar som var pinnade för origin före rotationen att gälla; en sida som fortfarande är signerad med en sådan nyckel körs i begränsat läge.
- **[SPEC-7.4.7]** En sida vars första besök ger begränsat läge enbart för att `_vy.<värd>` saknar `v=vy1`-post (SPEC-7.4.5), och vars manifest verifieras med den nyckel det anger, när nyckeln står i originens `/.well-known/vy-key` och, om origin serverar en nyckellogg, i loggen (SPEC-7.6.2), kan få `net`, från ABI 1.4 också `identity` (SPEC-G.2.7) och från ABI 1.7 också `messaging` (SPEC-J.2.1), och ingenting annat: klienten frågar användaren, säger att utgivaren inte är bekräftad, och beviljar `net` först efter ett ja, och bara när varje origin i sidans `net`-begäran är `https://` med sidans egen värd och port. En post som börjar med `v=vy1` när blanksteg, citattecken och byteordningsmärke tas bort, i vilka versaler som helst, men inte går att läsa räknas som en post och ger ingen fråga. Svaret gäller origin och hela nyckeln tillsammans och sparas så: en annan nyckel frågas på nytt, och det användaren beslutat för origin gäller inte här, eller tvärtom. Ingen nyckel pinnas, ingen logg och ingen efterträdare (SPEC-7.4.4) sparas, sidan är kvar i begränsat läge i allt annat, och nästa besök bedöms på nytt. En origin med pinnad nyckel (SPEC-7.4.4) omfattas inte.
- **[SPEC-7.4.8]** En sida vars första besök ger begränsat läge enbart för att uppslaget av `_vy.<värd>` misslyckas (SPEC-7.4.5), och som i övrigt uppfyller villkoren i SPEC-7.4.7, kan få `net` på samma sätt som där: klienten frågar, säger att utgivaren inte är bekräftad, och svaret gäller och sparas för origin och hela nyckeln tillsammans. Den kan inte få `identity` eller något annat, eftersom ingenting är känt om vad originens ägare har sagt i DNS. Klienten skriver i sin logg varför uppslaget misslyckades.
- **[SPEC-7.4.9]** En värd vars `_vy.<värd>` saknar `v=vy1`-post kan få sina nycklar av sin zon: värdens namn utan dess första etikett, när det har minst två etiketter (zonen för `ada.sidor.exempel.se` är `sidor.exempel.se`; `exempel.se` och en IP-adress har ingen). En TXT-post vid `_vy.<zon>` på formen `v=vy1; d=<nyckel>`, med zonens publika nyckel som 64 gemena hextecken, en post per nyckel, säger att zonen delegerar. Värden serverar då `https://<värd>/.well-known/vy-delegation`, högst 16 KB: en delegering per rad (tomma rader och rader som börjar med `#` hoppas över), varje rad gemena hextecken av `"vy-delegation 1"` och en nollbyte, värdens namn utan port och med små bokstäver med längden i en byte först, nyckeln (32 byte), och 64 byte Ed25519-signatur med en av zonens nycklar över allt före den. Vid första besök slår klienten upp `_vy.<zon>` när `_vy.<värd>` saknar post, litar på de nycklar som står både i `/.well-known/vy-key` och i en delegering som håller för värdens namn, och fortsätter med dem som med nycklar ur TXT-posterna: loggen (SPEC-7.6.2) och pinnen (SPEC-7.4.4). En zon utan `d=`-post delegerar inte, och sidan bedöms enligt SPEC-7.4.7; ett uppslag av `_vy.<zon>` som misslyckas bedöms som ett av `_vy.<värd>` som misslyckas (SPEC-7.4.8). Delegerar zonen men ingen nyckel står i båda eller filen inte kan hämtas, eller har `_vy.<zon>` en post som börjar med `v=vy1; d=` (läst som i SPEC-7.4.7) men ingen sådan post som går att läsa, ger det begränsat läge utan pinnad nyckel och utan fråga, eftersom sidan då inte är begränsad enbart för att posten saknas. En post som inte går att läsa bredvid en som går att läsa hoppas över, som bland TXT-posterna vid `_vy.<värd>`. En zon delegerar bara en nivå ned: en värd två etiketter under den har en annan zon. Zonen frågas bara vid första besök, som `_vy.<värd>`.
- **[SPEC-7.5.1]** Klienten skickar aldrig `Referer` och accepterar högst 3 omdirigeringar.

### 7.6 Transparenslogg

Loggen gör varje nyckel en utgivare tagit i bruk synlig i efterhand; den är en vanlig fil som vem som helst kan spegla och kontrollera utan att lita på servern (§17).

- **[SPEC-7.6.1]** Utgivarens nyckellogg ligger på `https://<värd>/.well-known/vy-log`, är högst 1 MB och ändras bara genom att poster läggs till: en post per rad (tomma rader och rader som börjar med `#` är kommentarer), varje rad den kanoniska CBOR-kodningen (SPEC-4.1.3) som gemena hextecken av en map {host, key_id, key, published, prev_hash}, där `host` är originens värd med `:port` när porten inte är 443, `key` den publika nyckeln (32 byte), `key_id` dess nyckel-id (SPEC-8.1.1), `published` ett datum `ÅÅÅÅ-MM-DD` och `prev_hash` SHA-256 av föregående posts kodning, 32 nollbyte för den första; loggens huvud är SHA-256 av sista postens kodning.
- **[SPEC-7.6.2]** Vid första besök och vid rotation hämtar klienten loggen; serverar origin en logg godtar klienten bara en nyckel som loggen listar för originens `host` och sparar loggens längd och huvud bredvid pinnen. En logg som inte kan hämtas eller vars kedja inte håller, en nyckel som saknas i loggen och en logg som inte längre börjar med de poster klienten sett (omskriven historik) ger begränsat läge (SPEC-7.4.3) utan att pinnarna ändras.
- **[SPEC-7.6.3]** En origin utan logg (svar 404) är tillåten i 1.0 och bedöms enbart enligt SPEC-7.4.2–7.4.6 och SPEC-7.4.9; har klienten en gång sparat ett huvud för origin ger en saknad logg begränsat läge.

## 8. Manifestet

- **[SPEC-8.1.1]** Obligatoriska fält: `abi` (`"MAJOR.MINOR"`), `name` (≤ 80 tecken), `summary` (≤ 2 KB), `lang` (BCP 47), `module` {hash, size, url?}, `memory_max`, `published` (datum som text `ÅÅÅÅ-MM-DD`, ISO 8601), `sig` {key_id, bytes}; en hash är SHA-256, kodad som 32 byte i CBOR och som `sha256:<64 hex>` i JSON-formen, och ett nyckel-id är de 16 första hextecknen av SHA-256 över den publika nyckeln.
- **[SPEC-8.1.2]** Valfria fält: `resources` (lista av {hash, size, mime, url?}, där en bild (`image/*`) dessutom har obligatoriska `w` och `h` i pixlar – modulen får storlekarna vid byggtid och värden avvisar en bild vars avkodade storlek avviker), `capabilities` (map enligt SPEC-8.2.1), `links` (lista av `vy://`- och `https://`-adresser), `fallback` (≤ 16 KB Markdown), `min_size` {w, h}, `icon` (resursindex till en bild), `source_url`, `skeleton` (resursindex), `later` (resursindex: den resursen och de efter den får komma när sidan redan har startat, SPEC-M.4.1; från ABI 1.10, och `icon` och `skeleton` står före den), `touch` {`buttons`, `no_stick`, `no_look`, `taps`} (vad sidan har av handkontrollen i SPEC-7.2.10, från ABI 1.9: `buttons` är en map från en knapp i SPEC-L.33.1, som `A` eller `LEFT`, till det som står på den, högst 10 tecken, inget som styr, inte syns, vänder textens riktning eller staplas på ett annat, och knappens eget tecken när det är tomt; bara de knapparna ritas; `no_stick` och `no_look` är sanna eller utelämnade, och `taps`, sant eller utelämnat, säger att ett kort tryck är där fingret är), `chunks` (lista av {hash, size, url?}), `embeds` (lista av `vy://`-adresser), `next_key_id` (16 hextecken, SPEC-7.4.4); ett `url` är blobbens adress i manifestformen (SPEC-7.2.1) och utelämnat betyder `/_vy/<64 hex>` relativt manifestet; okända fält avvisas, och en tom lista eller map utelämnas i den kanoniska kodningen.
- **[SPEC-8.1.3]** `memory_max` anges i wasm-sidor (64 KB), är högst 4096 och minst modulens initiala minne + 1 sida; `vy-manifest` validerar det och `check-abi` varnar för en modul vars initiala minne inte lämnar den sidan.
- **[SPEC-8.2.1]** Capabilities i 1.0 är en map från namn till objekt: `net` {origins: lista med ≤ 16 origins}, `storage` {quota_kb ≤ 16384}, `clipboard` {}, `hires_time` {}, `ime` {}, `persist_frame` {}.
- **[SPEC-8.2.2]** En capability som inte står i manifestet kan inte beviljas i efterhand.
- **[SPEC-8.2.3]** Standardpolicy: `net` för egen origin, `storage` upp till 1 MB och `ime` beviljas automatiskt; `clipboard` och `persist_frame` efter fråga; `hires_time` nekas som standard.
- **[SPEC-8.2.4]** Skrivning till urklippet beviljas implicit under en kopieringsgest: ett `clipboard_write` medan sidan hanterar det `KEY_DOWN` för Ctrl+C eller Ctrl+X som värden levererat till den lyckas utan capability `clipboard` (en skrivning på användarens egen begäran läcker inget); utanför gesten kräver `clipboard_write`, och alltid `clipboard_read`, capabilityn enligt SPEC-5.2.12 och SPEC-5.3.1. Inklistring med Ctrl+V är användarinmatning och levereras som `TEXT_INPUT` även till sidor i begränsat läge, utom en text som klienten har kopierat ur ett brev (SPEC-K.2.11); sidan kan aldrig läsa urklippet utan capabilityn `clipboard`. Medan musen är låst gäller varken gesten eller inklistringen: Ctrl+C, Ctrl+X och Ctrl+V är då tangenter som andra (SPEC-F.3.1).
- **[SPEC-8.2.5]** Från ABI 1.4 (bilaga G) finns capabilityn `identity` {}: ett manifest med `abi` 1.4 eller senare får begära den, och ett manifest med en lägre `abi` som begär den är ogiltigt. Den beviljas aldrig automatiskt och aldrig utan fråga (SPEC-G.2.1), och i begränsat läge bara enligt SPEC-G.2.7.
- **[SPEC-8.2.6]** Från ABI 1.7 (bilaga J) finns capabilityn `messaging` {}: ett manifest med `abi` 1.7 eller senare får begära den, och ett manifest med en lägre `abi` som begär den är ogiltigt. Den beviljas aldrig automatiskt och aldrig utan fråga, och i begränsat läge bara som SPEC-J.2.1 säger.
- **[SPEC-8.2.7]** Från ABI 1.8 (bilaga K) kan `messaging` begäras som `messaging` {sealed: true}: sidan är då förseglad (SPEC-K.2.1). Ett manifest med en lägre `abi` som har `sealed`, och ett förseglat manifest som också begär `clipboard`, är ogiltiga.
- **[SPEC-8.3.1]** `fallback` visas när modulen avvisas eller fönstret är mindre än `min_size`.

## 9. Säkerhetsmodell

- **[SPEC-9.1.1]** Varje flik körs i en egen OS-process med en egen wasmtime-instans.
- **[SPEC-9.1.2]** Rasterisering och GPU-kontext finns endast i huvudprocessen; sandboxad kod delar aldrig GPU-kontext.
- **[SPEC-9.1.3]** Flikprocessen körs utan filsystems- och nätverksåtkomst efter uppstart; värden kan verifiera det med en sond.
- **[SPEC-9.2.1]** Beviljade capabilities visas i adressfältet och kan återkallas var för sig av användaren.
- **[SPEC-9.3.1]** Resursgränser per flik verkställs av värden: minne enligt `memory_max`, 8 ms CPU per frame, 0 CPU i bakgrund utan `persist_frame`, 64 samtidiga nätverksanrop, 256 MB/min nätverk, `quota_kb` lagring.
- **[SPEC-9.3.2]** Värden kopierar högst dessa byte ur modulminnet per anrop: `log` 4 KB; `dl_text`, `text_measure`, `text_caret` 65 535; `dl_path` 65 535 × 9; `sem_node` 4 KB; `navigate`, `link_register` och `fetch_begin`-URL 2 KB; `fetch_begin`-kropp 1 MB; `state_*`-nyckel 256 byte; `state_put`-värde 1 MB; `clipboard_write` 1 MB. Ett `len` över taket ger `E_ARG` utan kopia. Per frame håller värden högst 65 536 semantiska noder, högst 4 096 länkar, högst 16 MB text i semantiskt träd och display list tillsammans och en display list på högst 32 MB, dess `END` medräknat; överskott ger `E_DL_FULL`.
- **[SPEC-9.3.3]** Vad 3D-lagret (bilaga D) kostar i rasteriseringens budget (SPEC-D.4.1) är klientens eget mått på sitt arbete och inte en del av ABI:t. Vy:s klient räknar så här: `SCENE` och varje `MESH` som ritas kostar 64 enheter var, som varje opkod i listan, och en `MESH` därtill en enhet per pixel i rutan i fönstret kring varje polygon som klippningen ger av en av dess trianglar (SPEC-D.7.1), och, när den kastar skugga och inte är `olyst`, en enhet per texel i rutan i skuggkartan kring varje polygon som klippningen mot kartans djup ger (SPEC-D.7.5). Rutan kring en polygon är kolumnerna från `⌊min x⌋` till `⌈max x⌉ + 1` och raderna från `⌊min y⌋` till `⌈max y⌉ + 1`, det sista talet oräknat, klämda till fönstret respektive kartan. En `MESH` som inte ritas enligt SPEC-D.6.3 kostar ingenting. I ABI 1.5 (bilaga H) kostar en `LOOK` och varje `LIGHT` 64 enheter var, som varje opkod i listan, och en `LOOK` därtill två enheter per pixel i fönstret; en `GLASS` kostar som en `MESH` som inte kastar skugga; och en polygon av en `MESH` eller `GLASS` som inte är `olyst` kostar `⌊(4 + k) · u / 4⌋` enheter där dess ruta har `u` pixlar och `k` av listans `LIGHT` når triangeln den är av: de vars `at` ligger närmare än `reach` lådan kring triangelns hörn i världen, med sidorna längs axlarna. Ett ljus som inte når triangeln lyser inte på någon punkt av den (SPEC-H.3.1). En `GLASS` som inte ritas enligt SPEC-H.2.6 kostar ingenting. I ABI 1.6 (bilaga I) kostar en `SHADE`, en `GRADE` och varje `RELIEF` 64 enheter var, som varje opkod i listan, och en `SHADE` därtill en enhet per pixel i fönstret; när dess `ao_strength` eller `shafts` är över 0 kostar därtill varje polygon av en `MESH` som inte är `olyst` `⌊u / 16⌋` enheter för förpasset (SPEC-I.3.1), där dess ruta har `u` pixlar. I ABI 1.9 (bilaga L) kostar en `BEND` som den `MESH` den vore med modellens hörn böjda (SPEC-L.3.1), och därtill en enhet per hörn i modellen, som klienten böjer för att räkna rutorna; en `BEND` som inte ritas enligt SPEC-L.2.5 kostar ingenting. En `TOON` kostar 64 enheter, som varje opkod i listan, och en enhet per pixel i fönstret för de jämnade kanterna (SPEC-L.7.5), och med `ink` över 0 därtill en enhet per pixel i fönstret för linjerna, och, när listan inte redan ritar förpasset för sin `SHADE` (SPEC-I.3.1), varje polygon av en `MESH` eller `BEND` som inte är `olyst` `⌊u / 16⌋` enheter för förpasset, där dess ruta har `u` pixlar (SPEC-L.7.3). En `FOCUS` kostar 64 enheter, som varje opkod i listan, och med `blur` över 0 därtill en enhet per pixel i fönstret, och, när listan inte redan ritar förpasset för sin `SHADE` eller `TOON`, varje polygon av en `MESH` eller `BEND` som inte är `olyst` `⌊u / 16⌋` enheter för förpasset (SPEC-L.9.1). Varje `RIM`, `MATTER`, `CUT`, `SHEER` och `WIND` och en `AIR` och en `CLOUDS` kostar 64 enheter, som varje opkod i listan; en `MESH` vars bild har en `WIND` räknas med sina hörn där vinden har flyttat dem (SPEC-L.29.1), i fönstret, i spegelbilden och i skuggkartorna. En `MIRROR` kostar 64 enheter och därtill en enhet per pixel i fönstret för spegelbildens egen yta, och varje `MESH` och `BEND` som ritas i spegelbilden därtill dess polygoners rutor i fönstret en gång till, sedda genom spegeln och räknade som i bilden (SPEC-L.23.1). En `FAR` kostar 64 enheter, och varje `MESH` och `BEND` som kastar skugga därtill en enhet per texel i rutan kring varje polygon i den andra skuggkartan, som i den första (SPEC-L.25.1). En `WATER` kostar som en `MESH` som inte kastar skugga, och därtill fyra enheter per pixel i rutan kring varje polygon för vågorna. En `MANY` kostar som de `MESH` dess instanser vore, utom att opkodens 64 enheter räknas en gång. En `SPARKS` eller `TRAIL` kostar som den `GLASS` den vore med de hörn och trianglar som klienten gör (SPEC-L.5.3), och därtill en enhet per hörn som den gör; en `SPARKS` eller `TRAIL` som inte ritas enligt SPEC-L.4.5 kostar ingenting. I en lista med `LOOK`, som ett fönster bara ritar på ett grafikkort (SPEC-11.3.4), kostar en `MESH`, `GLASS`, `BEND`, `SPARKS` eller `TRAIL` för sina polygoner bara `⌊U / 8⌋`, där `U` är summan av vad reglerna ovan ger för dess polygoner, i fönstret med ljusen och förpasset och i skuggkartan: ett grafikkort ritar de pixlar en triangel täcker och inte hela rutan kring den, och skuggkartan bara djup. Dess 64 enheter och enheterna per hörn räknas som förut, liksom opkodernas enheter per pixel i fönstret. Ett fönster som ritar lagret på ett grafikkort får räkna en `MESH`, eller en instans i en `MANY`, till det den kostade när den senast räknades, högst 64 bilder tidigare, medan den ligger där den låg och högst kan kosta dubbelt mot då. En som är ny, har flyttats eller böjs räknas till det mesta den kan kosta, eller på nytt i samma bild, och allt räknas på nytt i en bild där ögat har flyttats mer än två enheter eller vänts mer än 30 grader sedan bilden före. Ett lager som växer sakta förbi budgeten kapas alltså (SPEC-D.4.1) inom 64 bilder.
- **[SPEC-9.3.4]** Vad 3D-lagrets importer kostar av frame-budgeten (SPEC-D.4.5) är klientens eget mått på sitt arbete och inte en del av ABI:t. Vy:s klient debiterar så här: `m3_model` per byte av `len` när den läser byten; `dl_scene` och `dl_mesh` som andra `dl_*` per byte av sin opkod, och en `dl_mesh` som lägger sin `MESH` i listan därtill per triangel i modellen. `dl_look`, `dl_light` och `dl_glass` (bilaga H) debiteras likadant: per byte av sin opkod, och en `dl_glass` som lägger sin `GLASS` i listan därtill per triangel i modellen. `dl_shade`, `dl_grade` och `dl_relief` (bilaga I) debiteras per byte av sin opkod. `m3_skin` (bilaga L) debiteras per byte av `len` när den läser byten, som `m3_model`, och `dl_bend` per byte av sin opkod och, när den lägger sin `BEND` i listan, per triangel i modellen, som `dl_mesh`. `dl_sparks` och `dl_trail` debiteras per byte av sin opkod och, när de lägger sin opkod i listan, per triangel som SPEC-L.4.3 räknar för den, som `dl_glass`. `dl_water` debiteras per byte av sin opkod och, när den lägger sin `WATER` i listan, per triangel i modellen, som `dl_glass`; `dl_many` likadant, per triangel i modellen för varje instans (SPEC-L.16.2). `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror`, `dl_far`, `dl_sheer`, `dl_wind` och `dl_clouds` debiteras per byte av sin opkod. `res_read` (SPEC-L.32.3) debiteras 1 ns logisk tid för varje byte som kopieras.
- **[SPEC-9.3.5]** Vad ljudets importer (bilaga F) kostar av frame-budgeten (SPEC-5.3.3) är klientens eget mått på sitt arbete och inte en del av ABI:t. Vy:s klient debiterar `snd_sample` per byte av `len` när den läser byten, som `m3_model` (SPEC-9.3.4); ett ljud som nekas med `E_ARG` eller `E_QUOTA` läses inte och kostar som ett anrop, liksom `snd_drop` och `snd_play`, som inte kopierar något.
- **[SPEC-9.3.6]** Vad Brevs importer (bilaga J) kostar av frame-budgeten (SPEC-5.3.3) är klientens eget mått på sitt arbete och inte en del av ABI:t. Vy:s klient debiterar `msg_device`, `msg_seal` och `msg_open` per byte de läser ur modulens minne, som `id_sign`; att försegla och öppna görs av plånboken utanför sidans tid och debiteras inte sidan, och svarets byte i `MSG_DONE` debiteras som texten i `TEXT_INPUT`.
- **[SPEC-9.3.7]** Vad förseglad text (bilaga K) kostar av frame-budgeten är klientens eget mått och inte en del av ABI:t. Vy:s klient debiterar importerna per byte de läser ur modulens minne, som `msg_open`; att öppna, lägga ut och mäta görs i fönstrets process och debiteras inte sidan, och `LETTER`, `COMPOSE` och `FIND` kostar som en `RECT` av sin ruta (SPEC-K.3.4).
- **[SPEC-9.3.8]** Vad det kostar av frame-budgeten (SPEC-5.3.3) att värden läser ur modulminnet är klientens eget mått och inte en del av ABI:t. Vy:s klient debiterar varje byte den läser ur modulminnet i ett anrop med minst 1 ns logisk tid, också när anropet sedan nekas; det SPEC-9.3.4–9.3.7 och klientens övriga mått debiterar för samma anrop räknas in i det. Det ett anrop kan nekas för av längderna och id:n ensamma – ett tak (SPEC-9.3.2), en kvot, en modell som inte lever, ett urklipp värden inte har – prövas innan de byte det gäller läses. Det anropet måste läsa för att kunna pröva, som lagringens nyckel för kvoten, får läsas först och betalas som annan läsning.
- **[SPEC-9.3.9]** Vad värden kompilerar är klientens eget mått och inte en del av ABI:t. Vy:s klient räknar, när den validerar en modul, de instruktioner i varje funktion som den kompilerade koden förgrenar sig vid: `br`, `br_if`, `if`, `loop`, `br_on_null`, `br_on_non_null`, `br_on_cast`, `br_on_cast_fail`, `try_table`, `throw`, `throw_ref`, `call_indirect`, `return_call_indirect`, `table.get`, `table.set`, `table.grow`, `table.fill`, `table.copy`, `table.init`, `memory.grow`, `memory.fill`, `memory.copy` och `memory.init` en gång var, en `br_table` en gång för varje mål, standardmålet medräknat, och varje `block`, `loop` och `if` som har parametrar eller resultat en gång till. Den vägrar modulen innan något av den kompileras när en funktion har fler än 4 096, när funktionernas antal, vart och ett i kvadrat, summerar till mer än 2^25, eller när modulen har fler än 2^17 sammanlagt; felet säger vilken gräns det gäller, vilken funktion och varför. Gränserna håller den del av kompileringstiden som växer snabbare än antalet av det som räknas. Annat som en modul kostar att kompilera räknas inte här, som tid i proportion till modulens storlek och minne som växer med lokaler gånger block; det hålls av flikprocessens tidsgräns och minnestak för laddningen (jfr SPEC-13.1.4).
- **[SPEC-9.3.10]** Hur länge en sida får ta att laddas och hur mycket minne dess flikprocess får använda är klientens egna mått och inte en del av ABI:t. Vy:s klient ger i fönstret laddningen, från att flikprocessen får modulen tills `vy_init` har svarat, 10 sekunder, omkring tio gånger vad den största referenssidan tar, och 5 sekunder till för varje hel MiB som modulen är; ett felsökningsbygge, som kompilerar omkring tio gånger långsammare, ger 120 i stället för 10. Tar laddningen längre avslutar klienten flikprocessen, och fliken säger varför och kan laddas om. En flikprocess får använda sidans `memory_max` och 1 GiB till: i Windows är det jobbets gräns för processens minne, i Linux `RLIMIT_DATA`, och i macOS, där en sådan gräns inte kan sättas, ser fönstret efter flikprocessens minne medan sidan laddas. En flikprocess som går över avslutas, och bara den, och fliken säger varför. Headless-verktygen (`vy-cli render`, `conformance`, `bench` och skärmbilder) har ingen tidsgräns för laddningen.
- **[SPEC-9.3.11]** En sidas avkodade bilder (SPEC-6.5.1) får ta högst 256 MB i var och en av klientens processer, de mindre storlekar som 3D-lagret gör oräknade; gränsen är klientens eget mått. När en ny inte får plats släpper Vy dem som ingen frame har ritat på längst tid, men ingen som den pågående har ritat, och avkodar dem igen när de ritas, högst 256 MB på 120 frames. Bara när en enda frame ritar mer än så, eller sidan byter bilder fortare än så, är minnet fullt för den.
- **[SPEC-9.4.1]** En modul vars hash inte matchar manifestet körs aldrig.
- **[SPEC-9.4.2]** Kompilerad maskinkod för en modul sparas bara av huvudprocessen, under en nyckel som huvudprocessen själv räknar ut ur SHA-256 för de modulbyte den gav fliken, wasmtimes version och motorns inställningar. En flikprocess kan bara lämna kod för den modul den själv laddades med, högst en gång per laddning, och sparad kod körs bara i en flikprocess som laddats med samma modul.
- **[SPEC-9.5.1]** Origin är schema + värd + port; lagring, capabilities och cache-beslut är per origin.
- **[SPEC-9.5.2]** Ingen mekanism låter en origin läsa en annan origins lagring eller tillstånd.
- **[SPEC-9.5.3]** Varje anslutning klienten gör för en sida – sidans egen hämtning med varje omdirigering, moduler och resurser, nyckelfil och logg, och sidans egna anrop – prövas mot adressen som värden slås upp till: en loopback-adress (`127.0.0.0/8`, `::1`, `0.0.0.0/8`, `::`) nås bara från en sida vars egen adress är loopback, och en privat eller länklokal adress (`10.0.0.0/8`, `100.64.0.0/10`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `fc00::/7`, `fe80::/10`) bara från en sida vars egen adress är loopback, privat eller länklokal; en IPv4-adress i IPv6-form (`::ffff:a.b.c.d`) bedöms som IPv4-adressen. Sidans egen adress har klassen loopback för namnen i SPEC-7.1.3 och annars den mest offentliga klass dess värd slås upp till; sidans egen hämtning ansluter bara till en adress i den klassen eller en mer lokal, och en vägrad anslutning görs aldrig.
- **[SPEC-9.5.4]** Det en sida lagt i sin lagring skrivs till klientens lagringsfil när fliken göms, laddas om eller stängs, och dessutom medan sidan körs: en sekund efter att klienten skickat flikprocessen något som låter sidans kod köra, och en sekund till för varje hel megabyte som fliken senast sparade på det sättet, begär den lagringen av flikprocessen. Fliken besvarar varje begäran, med lagringen bara om något ändrats, och klienten skriver den när den kommer och begär inte på nytt förrän den fått svar. En klient vars process avbryts förlorar därför högst den tidens ändringar; ett strömavbrott kan ta mer. En sida som inget skickas till väcks inte för detta, och en ögonblicksbild som ingen begärt sparas inte. Klienten skriver bara det sidan har ändrat sedan den startade eller senast sparades: det en annan flik på samma origin har sparat under andra nycklar står kvar, och har två flikar ändrat samma nyckel gäller den som sparades sist. Kvoten (SPEC-9.3.1) räknas mot flikens egen kopia, så flera flikar på en origin kan tillsammans spara mer än en sidas kvot, högst 16 MB. Kan lagringsfilen inte läsas när en flik sparar lämnas den som den är.
- **[SPEC-9.5.5]** Användarens identitet (bilaga G) sparas i en fil i klientens datakatalog, som klienten gör läsbar bara för användaren där systemet har sådana rättigheter för en fil (annars är det katalogen i användarens profil som skyddar den), hålls av den process som har fönstret och ingen annan (SPEC-G.2.5), och glöms när användaren loggar ut: filen skrivs över och tas bort. Ett lösenord sparas aldrig, och det som visas av ett lösenord medan det skrivs är en punkt per tecken.
- **[SPEC-9.5.6]** Vad plånboken håller för Brev (bilaga J), och formaten den gör och öppnar (SPEC-J.2.9), är klientens eget mått och inte en del av ABI:t. Vy:s klient håller för varje origin och konto en enhet med egna nycklar, sessionerna med andras enheter och de kontonycklar den har pinnat, och sparar dem i en fil bredvid identitetens (SPEC-9.5.5), läsbar bara för användaren där systemet har sådana rättigheter, som glöms med den när användaren loggar ut. Ett brevs text sparas aldrig. Plånboken godtar ett Vy-ID-certifikat för en annans konto bara när den ID-tjänst som användarens egen identitet kommer från har signerat det, och ett vars tid har gått ut bara för en kontonyckel som den redan har pinnat; en nyckel pinnas bara med ett certifikat i sin tid, så en första kontakt, en ny motpart och en ny nyckel kräver ett sådant. Innan plånboken publicerar en enhet eller förseglar ett brev förnyar den identitetens certifikat när det har mindre än ett dygn kvar, och en enhet presenterar sig med det nyaste. Vy:s klient har formaten i `crates/vy-brev`, gör version 1 och öppnar bara den. En publicering är kontots Vy-ID-certifikat, enhetens certifikat signerat med identitetens nyckel, en signerad förnyckel och engångsnycklar som inte publicerats förut, signerat med enhetens nyckel över origin och frågan; ett bevis är enhetens id och en signatur över origin och frågan. Ett kuvert är högst 34 322 byte, med sin längd i block om 160 byte, och avsändarens certifikat, sessionen och brevets huvud ligger förseglade till mottagarenhetens identitetsnyckel; avsändarens identitetsnyckel bevisar att den förseglade det. En nyttolast börjar med sin art i en byte: 0 text och 1 sidans data, som sidan säger dem (SPEC-J.2.3), och 2 en vidarebefordran (SPEC-K.2.16), med namnet på det konto brevet först var från och dess ID-tjänsts värd, vart och ett med sin längd i en byte, och sedan texten.
- **[SPEC-9.5.7]** Var förseglad text finns är klientens eget mått och inte en del av ABI:t. Vy:s klient håller den i fönstrets process, per instans, aldrig på disk och aldrig i en inspelning av devtools (SPEC-11.4.1), som har handtag och höjder och vid uppspelning ritar förseglad text som tomma rutor; den glöms när instansen tar slut. Vilka origins som är förseglade (SPEC-K.2.1) sparas bredvid svaren om capabilities och glöms inte vid utloggning.
- **[SPEC-9.6.1]** Adressfältet ritas alltid av klienten; en modul kan inte rita utanför sin yta.
- **[SPEC-9.7.1]** Klienten byggs reproducerbart: samma commit byggd för samma mål med samma verktygskedja på samma slags maskin ger samma byte för varje binär och modul, oavsett arbetskopians sökväg, användare och tid; en signerad binär jämförs utan sin signatur, och ett paket, vars signatur beror på nyckeln, genom sin paketidentitet (SPEC-4.1.2). Varje release publicerar SHA-256 för varje fil den består av och ett byggrecept med commit, verktygskedja, maskin och kommandon.

## 10. Tillgänglighet och semantik

- **[SPEC-10.1.1]** Modulen bygger hela sitt semantiska träd via `sem_node` parallellt med display listen, med samma determinism, även för noder utanför fönstret; värden klipper trädet mot fönstret när det exponeras.
- **[SPEC-10.1.2]** Roller är den fasta listan i bilaga A; noder utan roll ignoreras av hjälpmedel.
- **[SPEC-10.2.1]** Värden exponerar trädet till plattformens tillgänglighets-API via AccessKit.
- **[SPEC-10.2.2]** Textmarkering kopierar den logiska strängen ur textnoder, aldrig pixlar.
- **[SPEC-10.2.3]** `vy-cli --dump-semantic` skriver trädet som JSON.
- **[SPEC-10.3.1]** Fokus ägs av värden och hålls ur trädet: Tab (USB HID 43) och Skift+Tab (Tab med modifierarbit 1; skifttangenterna själva är 225 vänster och 229 höger) konsumeras av värden, flyttar fokus till nästa respektive föregående fokuserbara nod i dokumentordning (med omlopp; från inget fokus till den första respektive sista) och levereras som `KIND_FOCUS` (ut för den gamla noden, in för den nya, `c = 1`); pekarfokus är också värdens: ett `POINTER_DOWN` flyttar fokus till den fokuserbara noden under pekaren, eller bort från alla, och `KIND_FOCUS`-händelserna levereras före pekarhändelsen (`c = 0`); Enter (40) och Escape (41) levereras som `KEY_DOWN`. Modulen följer värdens fokus: det finns ingen import för att begära fokus, och en sida som vill flytta fokus gör det genom att ändra trädet (noden som ska fokuseras registreras först i dokumentordning).
- **[SPEC-10.3.2]** Fokuserbara noder är de med rollerna `link`, `button`, `textbox`, `checkbox`, `radio`, `menuitem`, `tab` och `slider`; finns ingen sådan nod konsumeras Tab utan verkan. Fokus följer nod-id över frames: registreras den fokuserade noden inte i ett `vy_frame` levererar värden `KIND_FOCUS` ut för den (`b = 0`, `c = 0`) efter framen, och därefter har inget fokus.
- **[SPEC-10.3.3]** Fokusmarkeringen ritas av modulen utifrån `KIND_FOCUS`; värden ritar ingen fokusring.
- **[SPEC-10.4.1]** En sida utan semantiskt träd får publiceras men markeras som *otillgänglig* i adressfältet.
- **[SPEC-10.4.2]** En sida med inmatningsfält (`textbox`-noder) vars manifest inte begär `ime` avvisas av konformanssviten.
- **[SPEC-10.4.3]** En `textbox` som bara är bunden till en `COMPOSE` eller `FIND` (bilaga K) kräver inte `ime`: det som skrivs där är klientens.

## 11. Klientarkitektur

- **[SPEC-11.1.1]** Klienten är uppdelad i crates `vy-abi`, `vy-manifest`, `vy-proto`, `vy-runtime`, `vy-dl`, `vy-render`, `vy-shell`, `vy-cli` med de ansvar som anges i `CLAUDE.md`.
- **[SPEC-11.2.1]** Display lists skickas från flikprocess till huvudprocess över delat minne (ringbuffert per flik).
- **[SPEC-11.2.2]** En krasch i en flikprocess påverkar inte andra flikar eller huvudprocessen.
- **[SPEC-11.3.1]** `vy-cli render <adress eller fil> --out <png> --size WxH [--scale S]` ger en deterministisk PNG utan fönster.
- **[SPEC-11.3.2]** Headless-rendering och fönsterrendering använder samma kodväg i `vy-render` för avkodning, textformning, budget och opkodernas ordning: fönstrets mjukvaruväg får rita om bara det som ändrats sedan föregående frame och dela upp ytan i band som ritas parallellt, men varje bild den ritar är byte för byte den som headless-rendering ger för samma display list, storlek och skala; fönstret får i stället rita med en GPU-väg vars bild har högst 3 % pixlar där någon kanal avviker med mer än 2 nivåer från headless-bilden och ingen pixel där någon kanal avviker med mer än 64 nivåer, och som lämnar över till mjukvaruvägen vid varje fel; konformanssviten använder alltid headless-vägen.
- **[SPEC-11.3.3]** 3D-lagrets referens är reglerna i bilaga D.7 och, för ABI 1.5, H.3, för ABI 1.6, I.3, och för ABI 1.9, L.3, L.5, L.7 och de avsnitt i bilaga L som säger hur dess övriga opkoder för lagret ritas (SPEC-D.7.7). Konformansens guldbilder för lagret ritas efter dem av `vy-render`s mjukvaruväg, som räknar i `f32` eller noggrannare. En annan implementation av lagret, till exempel fönstrets GPU-väg, får i stället för talen i SPEC-11.3.2 skilja mer än 16 av 255 i någon kanal från mjukvaruvägens bild i högst 0,5 % av fönstrets pixlar; listans 2D-del ovanpå gäller som i SPEC-11.3.2.
- **[SPEC-11.3.4]** Ett fönster som inte ritar 3D-lagret på ett grafikkort, för att det ritar i mjukvara eller för att dess grafikkort inte kan rita lagret, ritar lagret med mjukvaruvägen (SPEC-11.3.3) när det kostar högst lika många enheter som fönstret har pixlar (SPEC-9.3.3), så att fönstret aldrig står still länge för en bild. Kostar det mer lämnas lagret oritat, som SPEC-D.7.8 tillåter: lagrets yta fylls med `clear`, listans 2D-del ritas eller kapas och redovisas som om lagret ritats, och klientens chrome säger att sidan behöver ett grafikkort. En lista med `LOOK` (bilaga H) kostar alltid mer än så, två enheter per pixel för glöden och kurvan (SPEC-9.3.3): ett lager i linjärt ljus behöver ett grafikkort i ett fönster, och lämnas det oritat fylls ytan med `clear` som det står, utan ljuset, glöden och kurvan i SPEC-H.3.3 till SPEC-H.3.5. Ett fönster som ritar lagret på ett grafikkort mäter vad det tar på kortet: har två av en sidas lager i rad, eller tre av dess 600 senaste, tagit mer än 500 ms lämnas sidans lager oritade på samma sätt så länge sidan är öppen, så att en sida inte kan låsa fönstret för de andra, och klientens chrome säger det. Det är det enda en bild i fönstrets mjukvaruväg får skilja sig i från headless-renderingen (SPEC-11.3.2); headless-rendering och konformanssviten ritar alltid lagret.
- **[SPEC-11.3.5]** Musens rörelse under låset (SPEC-E.2.3) räknas i klientens eget mått och är inte en del av ABI:t. Vy:s fönster lägger ihop systemets råa rörelse av musen och delar den med fönstrets skala, så att en enhet är ungefär en logisk pixel vid systemets vanliga pekarhastighet; headless är rörelsen fallets egna tal.
- **[SPEC-11.3.6]** Ljudet (SPEC-F.2.7) blandas i klientens eget mått, som inte är en del av ABI:t. Vy:s fönster blandar spelningarna till två kanaler om 16 bitar och 48 000 prover i sekunden, i heltal: samma spelningar ger samma bitar på varje dator. Ett ljud som spelas i en annan takt än blandningens läses genom ett filter, som ger det ljudet är mellan sina prover och tar bort det som är för ljust för blandningen. Klientens egen ljudstyrka är hälften av enhetens fulla utslag: det är vad en spelning på full styrka ger, och summan av allt som spelas hålls inom den. Går summan över vrids allt ned i samma ögonblick, båda kanalerna lika, och inom 10 ms tar i stället de starkaste ljuden över: de ger vika till en gemensam nivå där summan ryms, och det som är svagare än den ändras inte. Nivån höjs igen när summan har varit klart under i 50 ms; en summa som ryms ändras inte. Användaren kan i klienten välja hur mycket av en flik som hörs, som mest allt, och att båda kanalerna är lika (mono); ingen sida får veta det. Det som i fönstret tystnar innan ljudet har tagit slut (SPEC-F.2.3, SPEC-F.2.6, SPEC-F.2.8) tonas ut och är borta inom 15 ms, och spelningar som sidan ber om direkt efter varandra i samma anrop börjar på samma prov. Blandningen skickas till WASAPI på Windows, till en ljudkö i AudioToolbox på macOS och till ALSA på Linux när biblioteket finns; på Windows och macOS följer den med när en annan enhet blir systemets förvalda. Utgången öppnas när något ska höras och stängs när ingenting har spelats på en halv minut; en utgång som inte gick att öppna eller som slutade ta emot prövas igen vid en senare spelning, tidigast efter fem sekunder och med dubbelt så lång väntan för varje gång i rad, som mest fem minuter, och klientens logg får en rad när en utgång öppnas och en när ingen finns. Där ingen utgång tar emot blandningen, också en som är öppen men har stannat, hörs ingenting; spelningarna tar då slut efter klientens klocka (SPEC-F.2.8), och allt annat är som förut. Headless öppnas ingen enhet. Märket för en sida som låter (SPEC-F.2.8) står kvar en och en halv sekund efter att det sista ljudet tog slut, så att det inte blinkar i takt med korta ljud, och försvinner genast när ljudet bryts enligt SPEC-F.2.6.
- **[SPEC-11.3.7]** Tangenter kring muslåset är klientens eget mått utöver SPEC-F.3.1. En Ctrl-tangent som hölls nere när låset släpptes, av användaren, av klienten eller av sidan, är sidans tills den har släppts upp: tangenter som trycks med den gör inga kommandon i klienten, så en spelare som duckar när sidan släpper låset stänger inte fliken med nästa steg. Tangenten som tystar fliken (Ctrl+M i Vy) tystar också då. Meta (Cmd på en Mac) räknas inte som Ctrl i SPEC-F.3.1: klientens kommandon med Meta gäller också medan musen är låst. En flik vars sida har haft musen låst sedan den laddades stängs med Ctrl+W först vid ett andra tryck inom två sekunder från det första; efter det första står det i adressfältet, där sidan inte kan rita, att ett tryck till stänger fliken. En spelare vars lås släpptes utan att den märkte det, av spelets egen meny eller av att fönstret tappade fokus ett ögonblick, stänger alltså inte fliken, och med den sista fliken klienten, med ett enda tryck. Med Cmd+W och för en sida som inte har haft låset stängs fliken som förut med ett tryck. En nedhållen tangent är ett tryck: dess upprepningar varken frågar eller stänger. Och de tangenter som fönstersystemet självt hittar på när fönstret tappar eller får fokus, och de modifierare det då säger, räknar klienten inte som att användaren släppte eller tryckte en Ctrl-tangent: en Ctrl som hölls genom ett ögonblick utan fokus är fortfarande sidans.
- **[SPEC-11.3.8]** Hur klienten frågar användaren är klientens eget mått och inte en del av ABI:t. Vy:s fönster ställer varje fråga i sin egen rad, där adressen annars står: om en capability (SPEC-8.2.3), om en utgivare som inte är bekräftad (SPEC-7.4.7, SPEC-7.4.8), om att rensa en sidas lagring och om identitet (SPEC-G.2.1, SPEC-G.2.5); inloggningen ligger över flikraden och adressraden. Fönstret är aldrig smalare än 480 logiska pixlar, så att en frågas två rader har plats bredvid svaren: den första säger vilken sajt det gäller, och att utgivaren inte är bekräftad när den inte är det; den andra vad ett svar betyder, för identitet vad sajten får veta. Ett namn som är för långt för raden visas med "…" och sitt slut från en punkt i namnet, minst de två sista leden, och aldrig kapat inne i ett led, så att slutet av ett namn inte kan läsas som en annan sajts namn; har inte ens de två sista leden plats visas det näst sista ledet med sin början, och i sista hand det sista ledet ensamt och helt: aldrig namnets början, som vem som helst väljer. En rad som ändå inte har plats kapas i slutet, efter sajtens namn. Ett ja räknas först när frågan har synts i 0,7 s utan avbrott. Kom frågan fram under pekaren räknas ett ja dessutom först när pekaren har flyttats, så att ett andra klick på det som frågan har lagt sig över inte är ett ja; det gäller inte en fråga som följer på användarens svar på en annan utan att pekaren har flyttats, en tangent har gått till en sida eller en annan flik har visats däremellan. Ett nej räknas genast, och inget fält och ingen knapp i inloggningen står där ett svar står. Medan klienten frågar, i raden eller med inloggningen, står märket för en sida som låter (SPEC-F.2.8) kvar bredvid, och ingen sida får musen låst (SPEC-E.2.2); beskedet om Ctrl+W (SPEC-11.3.7) går före frågan och inloggningen så länge det visas. Adressfältet visar en adress som är för lång på samma sätt, med värden före sökvägen, och sidans märken och klientens knapp viker för värdens namn.
- **[SPEC-11.3.9]** Helskärm är klientens eget mått och inte en del av ABI:t, och bara användaren slår på och av den; ingen sida kan det. Vy:s fönster går till och från helskärm med F11 och med knappen längst till höger i flikraden. I helskärm fyller fönstret skärmen. Medan musen är låst där (SPEC-E.2.3), och fönstret varken frågar något (SPEC-11.3.8) eller har inloggningen, sökfältet eller utvecklarverktygen öppna eller adressfältet med tangenterna, och ingen ruta i bilaga K har tangenterna (SPEC-K.4.1, SPEC-11.3.13), döljs flikraden och adressraden och sidan får hela fönstret. Mitt i överkanten står då en rad som sidan inte kan rita över (SPEC-9.6.1): sidans värd, vid sitt slut när den inte får plats (SPEC-11.3.8), och alltid hela: att musen är låst och att Escape släpper den (SPEC-E.2.5), att sidan hörs eller är tystad (SPEC-F.2.8) och att den körs i begränsat läge (SPEC-7.4.7). En länks adress visas inte medan musen är låst. När låset släpps kommer raderna tillbaka, och med dem knappen som lämnar helskärmen.
- **[SPEC-11.3.10]** Vad klienten gör med en sida som tar för lång tid, efter det tvingande `vy_suspend` som budgeten ger (SPEC-5.3.3) och med ett anrop som når den hårda gränsen, är klientens eget mått och inte en del av ABI:t. Vy:s fönster stoppar aldrig en sida som har startat för att den tar för lång tid. Efter det tvingande `vy_suspend` vilar sidan 250 ms och körs sedan igen, med budgetens räkning från början och utan `VISIBILITY`: den får en bild om den har bett om en (SPEC-6.2.1), med tiden sedan den förra som `dt_ms` (SPEC-5.1.2). Det som kommer till sidan medan den vilar ges till den i ordning när den körs igen, och döljs fliken medan sidan vilar tar vilan slut genast. Ett anrop som når den hårda gränsen avbryts och räknas som ett överskridande, också budgetens egna anrop in i sidan, och sidan körs vidare med det minne anropet lämnade; en avbruten `vy_frame` ger ingen bild, och sidan får en ny för samma begäran. Bara ett `vy_init` som når gränsen lämnar sidan ostartad.
- **[SPEC-11.3.11]** Hur klienten frågar om `messaging` och om en motpart i Brev (bilaga J) är klientens eget mått och inte en del av ABI:t. Vy:s fönster ställer frågorna i sin egen rad som SPEC-11.3.8 säger. Frågan om `messaging` säger vilken sajt som frågar och att sajten får veta vem användaren är och skicka och ta emot krypterade brev i användarens namn med nycklar som stannar i klienten; när ingen är inloggad är svaren att logga in och nej, som för identitet. Frågan om en motpart säger kontots namn och ID-tjänst, och vid en ny nyckel för ett konto som plånboken känner att nyckeln är en annan än förut. Ett ja räknas som i SPEC-11.3.8.
- **[SPEC-11.3.12]** Hur skrivrutan och sökrutan i bilaga K ser ut, och hur klienten frågar om vidarebefordran, är klientens eget mått och inte en del av ABI:t. Vy:s fönster ritar rutorna i den fasta stil och den färg sidan valde (SPEC-K.2.4), med klientens egen markör och markering, och frågar i sin rad som SPEC-11.3.11, med båda kontonas namn och ID-tjänst. Rollen `ui` är samma typsnitt för alla sidor.
- **[SPEC-11.3.13]** Vad klienten säger i sin egen rad om förseglad text (bilaga K) är klientens eget mått och inte en del av ABI:t. Medan en ruta har tangenterna (SPEC-K.4.1) står ett märke i Vy:s adressfält, där sidan inte kan rita (SPEC-9.6.1): "förseglad ruta: sidan ser inte det du skriver", eller "förseglad ruta" när adressen annars inte skulle ha sin plats; en ruta som sidan har ritat själv får inget märke, och i helskärm står raderna kvar så länge märket gör det (SPEC-11.3.9). Frågan om `messaging` (SPEC-11.3.11) säger i varje formulering om sidan är förseglad och aldrig ser texten i breven, eller läser breven, som en sida utan bilaga K gör. Frågan om att kopiera ett brev (SPEC-K.2.11) säger vilken sajt som frågar och att andra program kan läsa urklippet; svaren är att kopiera och att avbryta, och ett ja räknas som i SPEC-11.3.8. Frågan om att vidarebefordra ett brev (SPEC-K.2.10) säger vilken sajt som frågar, det konto brevet först var från, för ett vidarebefordrat brev som dess avsändare uppger det och då också det konto som skickade det, och det konto det skulle gå till, vart och ett med namn och ID-tjänst som i frågan om en motpart (SPEC-11.3.11) och med tjänstens värd visad som ett för långt namn i SPEC-11.3.8, och att mottagaren får det som vidarebefordrat från det första kontot (SPEC-K.2.16); svaren är att skicka och att avbryta, och ett ja räknas som i SPEC-11.3.8. När Ctrl+C har lagt användarens markering i ett brev i urklippet (SPEC-K.4.3) står "Kopierat ur ett brev" i adressfältet i några sekunder, eller "kopierat brev" när adressen annars inte skulle ha sin plats, så att användaren alltid vet att ett brev har hamnat där. Håller klienten tillbaka en text som användaren klistrar in eller som inmatningsmetoden lämnar, för att den är ett brev som klienten har kopierat (SPEC-K.2.11), står det i adressfältet i några sekunder: "Vy klistrar inte in ett kopierat brev i en sida", eller "kopierat brev klistras inte in" när adressen annars inte skulle ha sin plats.
- **[SPEC-11.3.14]** Handkontrollen (SPEC-L.33) läses i klientens eget mått, som inte är en del av ABI:t. Vy:s fönster läser högst fyra kontroller, på Windows genom XInput och på Linux genom `/dev/input/js0` till `js3` i Xbox-drivrutinens ordning och för Sonys kontroller i deras drivrutins, och inga på macOS. Det läser dem bara medan en sida med ABI 1.9 visas, i en egen tråd ungefär 250 gånger i sekunden. De 15 procenten av en spaks väg som ligger närmast mitten är vila, och resten delas om så att den börjar på 0; av en avtryckares väg är de första 5 procenten vila. Hela vägen ges i 127 steg åt varje håll, så att det finaste i just den här kontrollen inte går att läsa. En knapp som trycks ned och släpps mellan två frames är nere i den första av dem. Medan klienten frågar användaren något som en muslåsning ger vika för (SPEC-E.2.4) är kontrollen inte sidans.
- **[SPEC-11.3.15]** Ljudlistan (SPEC-M.3.1) blandas i klientens eget mått, som inte är en del av ABI:t, tillsammans med spelningarna i SPEC-11.3.6 och under samma ljudstyrka. Vy:s fönster räknar den i block om 240 prover med operationer som ger samma bitar på varje dator: samma listor vid samma block ger samma blandning. Det som ändras glider till det nya inom omkring 50 ms. En röst med en plats hörs i hörlurar genom filtren i ett uppmätt öra, tredje ordningens klotytfunktioner och tiden mellan öronen, och i högtalare och mono som styrka mellan vänster och höger, aldrig i den ena ensam; användaren väljer i klienten vilket, och utan ett val gäller det systemet säger om enheten, annars högtalare, och klienten visar en gång, tills den startas om, vilket det är när en lista med platser hörs och varken användaren eller systemet har sagt något. Styrkan faller som `near` genom avståndet och når noll mjukt vid `far`; en vägg och ett långt avstånd tar diskanten först. Ekot är ett enda för hela listan. En röst som börjar efter sitt ljuds första prov tonas in, och en som tar slut före dess sista tonas ut, var och en på 5 ms, så att två delar av samma inspelning skarvas utan märke. Utgången öppnas och stängs som i SPEC-11.3.6, och en lista som går vidare ohörd håller den inte öppen.
- **[SPEC-11.4.1]** Devtools kan spela in alla events och värd-svar för en session och spela upp dem mot samma modul för exakt reproduktion.
- **[SPEC-11.5.1]** Klienten har inget tilläggssystem.

## 12. Utvecklingsflöde

- **[SPEC-12.1.1]** Varje normativ mening i denna spec refereras av minst ett test; `tools/spec_trace.py` blockerar CI annars.
- **[SPEC-12.1.2]** En klient som passerar konformanssviten är en Vy-klient.
- **[SPEC-12.2.1]** Varje PR passerar: fmt, clippy utan varningar, `cargo test --workspace`, spec-spårning, modulbygge med ABI-kontroll.
- **[SPEC-12.2.2]** Från M1: pixeldiff högst 0,1 % mot guldbilder, annars uttryckligt guldbyte i PR:en.
- **[SPEC-12.2.3]** Från M3: ingen prestandaregression över 5 % mot §13.
- **[SPEC-12.2.4]** Från M5: konformanssviten mäter varje frame i varje modulfall mot budgeten i SPEC-5.3.3; ett fall där en frame överskrider den, i bränsle eller i rasterisering, underkänns om det inte självt skriptar överskridandet.
- **[SPEC-12.3.1]** Klientbinären är högst 30 MB; varje crate under `crates/` tillsammans med `SPEC.md` och `CLAUDE.md` ryms under 400 000 tokens (byte/4 över git-spårade textfiler); hela kodbasen rapporteras men begränsas inte.

## 13. Prestandabudget

Referensmaskin: bärbar dator från 2020 med integrerad grafik, 8 GB RAM, 50 Mbit/30 ms RTT. P95 över 100 körningar.

- **[SPEC-13.1.1]** Klient kallstart till tomt fönster: ≤ 150 ms.
- **[SPEC-13.1.2]** Enter till första bild vid cache-träff: ≤ 100 ms.
- **[SPEC-13.1.3]** Enter till första bild vid kall hämtning av 300 KB-modul: ≤ 400 ms.
- **[SPEC-13.1.4]** Kompilering av 300 KB-modul: ≤ 60 ms; 0 ms vid kompileringscache-träff.
- **[SPEC-13.2.1]** Rasterisering av 2 000 opkoder: ≤ 2 ms.
- **[SPEC-13.2.2]** Input till pixel: ≤ 16 ms.
- **[SPEC-13.2.3]** Kontinuerlig scroll av textsida: 60 fps utan tappade frames; textcache-träff > 95 %.
- **[SPEC-13.3.1]** Klient med 10 textflikar: ≤ 400 MB RSS.
- **[SPEC-13.3.2]** Göm flik utan `persist_frame`: 0 % CPU.
- **[SPEC-13.4.1]** En modul som bryter 8 ms-budgeten på referensmaskinen publiceras inte av SDK:t utan `--allow-slow`.

## 14. Färdplan

Se `CLAUDE.md`. M0 (spec, testskal, CI) ✓ → M1 (headless) ✓ → M2 (ABI-frys, referenssidor) ✓ → M3 (klient, server) → M4 (härdning) → M5 (1.0).

## 15. Avgjorda frågor

Inga öppna frågor återstår inför frysningen (M2-grinden). Besluten, med motivering i granskning 0002 och 0003:

- `dl_path` tar en binär kommandolista (bilaga C, SPEC-C.1.2), inte SVG-syntax.
- Ingen delad typsnittscache över origins; cachen är per origin som all annan lagring (SPEC-9.5.1).
- Core wasm, inte component model, i 1.0 (SPEC-4.1.4); mätt i M1, omprövas tidigast i 2.0.
- `fallback` som hel sida utan modul kommer i 1.1 (§16).
- Transparensloggen för nycklar drivs av projektet i första instans och specas speglingsbar (§17, M4).

## 16. Möjliggörare (1.1 och framåt)

Capabilities och mekanismer som återskapar det webben har: `file`, `autofill`, `spellcheck`, `socket`, `media`,
`print`, `capture`, `geo`, `notify`, `embed`, `native_ui`, `worker`, `compute`, `rtc`; `skeleton` och
strömmad kompilering; `chunks`; `prefs_get`/`PREFS`; `vy_state_get`/`vy_state_set`; textindex vid
publicering; komponentregister. Specificeras med egna id:n när respektive version påbörjas.

## 17. Produktform: klient, Studio och serversida

Icke-normativt. Vy är tre lager som delar ett kontrakt: en tunn klient (`vy-shell`), ett skaparverktyg
som själv är en Vy-sida (Studio, 1.1, med capabilities `file`, `net`, `storage`) och en serversida utan
kärna: `vy-serve` (statisk server för paket, nycklar, textindex och HTML-fallback, M3), en transparenslogg
för utgivarnycklar (M4) och ett komponentregister med sökindex (1.3). Allt förtroende sitter i signaturen,
aldrig i en server. Ordning: `vy-serve` först, Studio efter SDK och `file`, loggen med signering,
registret sist.

Studios första form (M4) är `vy-dev`: `vy-dev serve` bygger en sida i en projektkatalog vid varje
ändring och serverar den på `vy://localhost:8080/<namn>`, och Studio, en vanlig 1.0-sida på
`vy://localhost:8081/` med `net` mot sin egen origin, skickar uppdrag till Claude Code i projektet och
visar agentens logg, byggloggen och sidans adress. Sidan under utveckling och Studio ligger på olika
origins (SPEC-9.5.1), så sidan kan inte styra agenten; se `docs/DEVELOPING.md`.

---

## Bilaga A: ABI-konstanter

### Felkoder

| Kod | Namn |
| --- | --- |
| 0 | `OK` |
| -1 | `E_DENIED` |
| -2 | `E_ARG` |
| -3 | `E_OOM` |
| -4 | `E_QUOTA` |
| -5 | `E_RATE` |
| -10 | `E_DL_STATE` |
| -11 | `E_DL_FULL` |
| -12 | `E_DL_CLIP` |
| -20 | `E_RESOURCE` |
| -21 | `E_STYLE` |
| -30 | `E_ORIGIN` |
| -31 | `E_NET` |
| -32 | `E_TOO_LARGE` |
| -40 | `E_GESTURE` |

- **[SPEC-A.1.1]** Felkoderna ovan är de enda statuskoderna i ABI 1.0 och deras numeriska värden ändras aldrig.

### Event-typer (`kind` i `vy_event`)

| Kind | Namn | a | b | c | d |
| --- | --- | --- | --- | --- | --- |
| 1 | `POINTER_MOVE` | x × 100 | y × 100 | knappar | modifierare |
| 2 | `POINTER_DOWN` | x × 100 | y × 100 | knapp | modifierare |
| 3 | `POINTER_UP` | x × 100 | y × 100 | knapp | modifierare |
| 4 | `SCROLL` | dx × 100 | dy × 100 | 0 pixlar / 1 rader | modifierare |
| 5 | `KEY_DOWN` | keycode (USB HID) | modifierare | repeat | – |
| 6 | `KEY_UP` | keycode | modifierare | – | – |
| 7 | `TEXT_INPUT` | ptr | len | – | – |
| 8 | `IME_COMPOSE` | ptr | len | markör | – |
| 9 | `POINTER_LEAVE` | – | – | – | – |
| 10 | `FOCUS` | nod-id | 1 in / 0 ut | 0 mus / 1 tangentbord | – |
| 20 | `FETCH_DONE` | req_id | HTTP-status eller negativ felkod | bytes | – |
| 30 | `VISIBILITY` | 1 synlig / 0 gömd | – | – | – |
| 31 | `BUDGET` | ms använt | ms tillåtet | 1 = sista varningen | – |
| 32 | `CAPABILITY` | capability-id | 1 beviljad / 0 återkallad | – | – |

- **[SPEC-A.2.1]** Event-typerna ovan och deras argumentordning ändras aldrig inom 1.x; nya typer får nya nummer.

### Pekarknappar (`c` i `POINTER_DOWN` och `POINTER_UP`; bitar i `POINTER_MOVE`)

| Knapp | Namn |
| --- | --- |
| 1 | primär |
| 2 | sekundär |
| 3 | mitten |
| 4 | bakåt |
| 5 | framåt |

- **[SPEC-A.2.2]** `POINTER_DOWN` och `POINTER_UP` bär knappen i `c` enligt tabellen ovan; `POINTER_MOVE` bär i `c` en mask där bit `n − 1` är satt för varje nedtryckt knapp `n`; de fem knapparna ovan är de enda i 1.0.

### Semantiska roller

1 text, 2 heading, 3 link, 4 button, 5 textbox, 6 checkbox, 7 radio, 8 list, 9 listitem, 10 image, 11 table,
12 row, 13 cell, 14 nav, 15 main, 16 region, 17 dialog, 18 menu, 19 menuitem, 20 tab, 21 tabpanel,
22 progress, 23 slider, 24 separator.

- **[SPEC-A.3.1]** Rollerna 1–24 ovan är de enda i 1.0.

### Capability-id (`a` i `CAPABILITY`)

| Id | Capability |
| --- | --- |
| 1 | `net` |
| 2 | `storage` |
| 3 | `clipboard` |
| 4 | `hires_time` |
| 5 | `ime` |
| 6 | `persist_frame` |

- **[SPEC-A.4.1]** Capability-id 1–6 ovan följer ordningen i SPEC-8.2.1 och ändras aldrig; en ny capability får ett nytt nummer.

### Modifierarbitar (`modifierare` i pekar-, rullnings- och tangenthändelser)

| Bit | Tangent |
| --- | --- |
| 1 | Skift |
| 2 | Ctrl |
| 4 | Alt / Option |
| 8 | Meta (Cmd / Win) |

- **[SPEC-A.5.1]** Modifierarbitarna ovan är de enda i 1.0; övriga bitar är 0 och nya tangenter får nya bitar.

## Bilaga B: manifestexempel

Se `conformance/manifests/hello.json` (JSON-form av den kanoniska CBOR-kodningen).

## Bilaga C: display list-opkoder

Buffertformat mellan flikprocess och huvudprocess. Varje post börjar med en `u8`-opkod följd av fasta fält,
little-endian. Koordinater `f32` i logiska pixlar, färger `u32` som `0xRRGGBBAA`.

| Op | Namn | Fält | Byte |
| --- | --- | --- | --- |
| 0x01 | `RECT` | x, y, w, h, radius: f32; color: u32 | 25 |
| 0x02 | `TEXT` | x, y, max_w: f32; style_id: u16; len: u16; utf8[len] | 17 + len |
| 0x03 | `IMAGE` | x, y, w, h: f32; resource_id: u16; fit: u8 | 20 |
| 0x04 | `PATH` | color: u32; stroke_w: f32; n: u16; n × (u8 typ + 2 × f32) | 11 + 9n |
| 0x05 | `CLIP_PUSH` | x, y, w, h, radius: f32 | 21 |
| 0x06 | `CLIP_POP` | – | 1 |
| 0x07 | – | reserverad (`LINE` utgick före frysningen) | – |
| 0x08 | – | reserverad (`SHADOW` utgick före frysningen) | – |
| 0xFF | `END` | – | 1 |

- **[SPEC-C.1.1]** Opkoderna ovan med angivna fältordningar och storlekar är display list-formatet i 1.0; 0x07 och 0x08 är reserverade och förekommer aldrig i en 1.x-lista; linjer ritas med `dl_path`.
- **[SPEC-C.1.2]** Path-kommandon är 9 byte: `u8` typ (0 moveTo, 1 lineTo, 2 quadTo, 3 close) följt av två `f32`; `quadTo` följs av ett extra kommando med kontrollpunkten.
- **[SPEC-C.1.3]** *utgått* (gällde `SHADOW`, som inte finns i 1.0).

## Bilaga D: ABI 1.1

Tillägg till ABI 1.0 enligt SPEC-5.3.5: nya nummer, inga ändrade. §5, bilaga A och bilaga C står orörda och
gäller fullt ut i en 1.1-klient. Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`; det
§15–17 lovar "i 1.1" gäller specens version och står inte här. Hotanalys:
`docs/reviews/hotanalys-dl-sprite.md` och, för 3D-lagret (D.4–D.7), `docs/reviews/hotanalys-3d-lager.md`.
Bilagan fryses med den första klient som släpps med `abi_version()` 101 (SPEC-D.1.2); statusraden överst
säger vilken release det är.

### D.1 Version

- **[SPEC-D.1.1]** ABI 1.1 är ABI 1.0 med tilläggen i den här bilagan: en 1.1-klient returnerar 101 från `abi_version()` och ger `abi_minor` 1 till `vy_init`, och ingen signatur, opkod eller kod ur 1.0 är ändrad eller borttagen.
- **[SPEC-D.1.2]** ABI 1.1 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A och bilaga C inte ändras sedan ABI 1.0 frystes (SPEC-5.3.5); det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### D.2 Importer

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 33 | `dl_sprite(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, flags: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | 1.1 |

- **[SPEC-D.2.1]** `dl_sprite` är ny i 1.1 med signaturen ovan, den trettiotredje importen i förteckningen (en import känns igen på sitt namn): den lägger en `SPRITE` (SPEC-D.3.1) i den öppna listan, kräver ingen capability, och avkodar och cachar bilden som `dl_image` (SPEC-6.5.1).
- **[SPEC-D.2.2]** `dl_sprite` prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_RESOURCE` när `resource_id` inte är en resurs i paketet (0 är modulen själv, SPEC-4.5.1), när bilden inte går att avkoda eller avviker från manifestets mått (SPEC-6.5.1), eller när klientens minne för paketets avkodade bilder är fullt (gränsen är klientens egen); `E_ARG` när källrektangeln inte ligger helt inom bilden, det vill säga om inte `sx ≥ 0`, `sy ≥ 0`, `sw ≥ 1`, `sh ≥ 1`, `sw` är högst bildens bredd och `sx` högst bredden minus `sw`, `sh` är högst bildens höjd och `sy` högst höjden minus `sh`, eller när `flags` har någon annan bit än 0 och 1 satt. Ett anrop som returnerar ett fel lägger ingenting i listan.

### D.3 Opkoder

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x09 | `SPRITE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; flags: u8 | 28 | 1.1 |

- **[SPEC-D.3.1]** `SPRITE` är opkod 0x09 med fälten ovan i den ordningen, little-endian, 28 byte med opkoden; den skapas bara av `dl_sprite`, och 0x07 och 0x08 förblir reserverade.
- **[SPEC-D.3.2]** `SPRITE` ritar källrektangeln `(sx, sy, sw, sh)`, räknad i bildens egna pixlar från övre vänstra hörnet, över målrektangeln med närmaste granne och utan filtrering, och urvalet räknas i heltal. Målrektangelns kanter i fysiska pixlar är `x·s`, `(x + w)·s`, `y·s` och `(y + h)·s`, där `s` är skalan (SPEC-6.3.1) som `f32` och varje summa och varje produkt för sig avrundas till närmaste `f32` (IEEE 754 binary32, summan före produkten, ingen sammanslagen multiplikation och addition). Varje kant `v` ger ett heltal antal sextondels pixlar, `⌊16·v + ½⌋` (en halva går alltså mot plus oändligheten, också för negativa tal): `L`, `R`, `T` och `B`. Från kanterna räknas allt exakt i heltal, inte i `f32`: `⌊16·v + ½⌋` är golvet av det exakta talet, och produkterna i kvoterna nedan slår inte runt (64 bitar räcker). Den fysiska pixeln `(px, py)` ritas när `L ≤ 16·px + 8 < R` och `T ≤ 16·py + 8 < B`, och får då färgen av exakt en källpixel, den i kolumn `sx + ⌊(16·px + 8 − L) · sw / (R − L)⌋` och rad `sy + ⌊(16·py + 8 − T) · sh / (B − T)⌋`, lagd över det som redan är ritat med bildens egen alfa, som för `IMAGE`. Ingen pixel utanför källrektangeln påverkar resultatet.
- **[SPEC-D.3.3]** `flags` bit 0 speglar vågrätt och bit 1 lodrätt: med bit 0 satt tas källrektangelns kolumner i omvänd ordning, kolumn `sx + sw − 1 − k` där SPEC-D.3.2 ger `sx + k`, och med bit 1 satt raderna, rad `sy + sh − 1 − k` där den ger `sy + k`; målrektangeln och vilka pixlar som ritas är desamma. Spegling uttrycks bara så: en målrektangel med `w ≤ 0` eller `h ≤ 0` har inga pixlar enligt SPEC-D.3.2 och ritar ingenting.
- **[SPEC-D.3.4]** Den som ritar litar inte på listan: en `SPRITE` ritar ingenting, och hämtar ingen pixel ur någon bild, när bilden saknas eller inte är avkodad hos den som ritar, när `sw` eller `sh` är 0 eller `sx + sw` eller `sy + sh` är större än den bildens bredd respektive höjd, när `flags` har en annan bit än 0 och 1 satt, när `x`, `y`, `w` eller `h` inte är ett ändligt tal med belopp högst 2^24, eller när någon av målrektangelns kanter i fysiska pixlar (SPEC-D.3.2) har ett belopp över 2^31.

### D.4 3D-lagret

Bakgrunden, förslaget och facit som lagret ritar står i `docs/3d-lager/README.md`. Den här bilagan är den
normativa texten och gäller där de skiljer sig.

- **[SPEC-D.4.1]** En sida kan rita ett 3D-lager: modeller som den laddar upp en gång med `m3_model` (SPEC-D.5.1), och i en frame en `SCENE` (SPEC-D.6.1) följd av `MESH` (SPEC-D.6.2). Den som ritar en lista med en `SCENE` ritar först lagret över hela fönstret enligt D.7 (ett fönster som inte ritar lagret på ett grafikkort får lämna ett tungt lager oritat, SPEC-D.7.8), och därefter listans övriga opkoder ovanpå i sin ordning, som i en lista utan lager. Lagret räknas mot rasteriseringens budget (SPEC-5.3.3) före listans övriga opkoder, med klientens eget mått på vad en `MESH` kostar (SPEC-9.3.3): lagret ritar listans `MESH` i ordning så länge deras summa ryms i budgeten; den första som inte ryms ritas inte, inte heller någon `MESH` efter den eller någon av listans övriga opkoder, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3). Skuggkartan ritas bara av de `MESH` som ritas.
- **[SPEC-D.4.2]** Listans 3D-del är en `SCENE` och de `MESH` som följer närmast efter den, och den står först i listan; en lista har högst en `SCENE`. `dl_scene` i en lista som redan har en opkod ger `E_DL_STATE`, och `dl_mesh` ger `E_DL_STATE` när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE` eller `MESH`.
- **[SPEC-D.4.3]** En lista har högst 4 096 `MESH`, och deras modeller har, räknade en gång för varje `MESH` som ritar dem, sammanlagt högst 1 000 000 trianglar och högst 1 000 000 hörn; en `dl_mesh` som skulle gå över någon av gränserna ger `E_DL_FULL`.
- **[SPEC-D.4.4]** En instans har högst 4 096 levande modeller med sammanlagt högst 64 MiB, räknat som summan av deras `len` (SPEC-D.5.1); en `m3_model` som skulle gå över ger `E_QUOTA`.
- **[SPEC-D.4.5]** Vad 3D-lagrets importer kostar av frame-budgeten (SPEC-5.3.3) är klientens eget mått på sitt arbete, som för alla importer, och inte en del av ABI:t (SPEC-9.3.4). En `m3_model` som returnerar `E_ARG` innan den läser byten vid `ptr` (SPEC-D.5.1) debiteras inte för dem.

### D.5 Importer för 3D-lagret

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 34 | `m3_model(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.1 |
| 35 | `m3_drop(model: i32) -> i32` | `(i32) -> i32` | 1.1 |
| 36 | `dl_scene(ptr: i32) -> i32` | `(i32) -> i32` | 1.1 |
| 37 | `dl_mesh(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 1.1 |

- **[SPEC-D.5.1]** `m3_model` läser `len` byte vid `ptr`, little-endian: `n: u32`, `k: u32`, `n` hörn om 36 byte (`x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8`) och `k` index (`u16`). Den prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `len` är under 8 eller över 8 + 36 · 65 536 + 2 · 3 000 000 (utan kopia), eller när byten inte ligger i modulens minne; `E_ARG` när `n` inte är 1–65 536, `k` inte är en multipel av 3 från 3 till 3 000 000, `len` inte är `8 + 36·n + 2·k`, ett index är `n` eller större, ett läge, en normal eller en bildkoordinat inte är ett ändligt tal med belopp högst 2^20, eller ett hörns fjärde färgbyte inte är 0; `E_QUOTA` enligt SPEC-D.4.4, eller när instansen redan har fått id 2^31 − 1. Annars blir modellen levande och `m3_model` returnerar dess id: 1 för instansens första modell och sedan ett mer än det föregående, så att ett id aldrig återanvänds och aldrig är negativt. Den kräver ingen capability och gäller med eller utan öppen lista.
- **[SPEC-D.5.2]** `m3_drop(model)` returnerar 0 och släpper modellen när `model` är en levande modells id, och annars `E_ARG`. Ett släppt id blir aldrig levande igen, och en `MESH` vars modell är släppt när listan ritas ritar ingenting.
- **[SPEC-D.5.3]** `dl_scene(ptr)` läser 172 byte vid `ptr`: de 43 `f32` som `SCENE` har efter opkoden, i samma ordning (SPEC-D.6.1). Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-D.4.2; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne eller ett värde bryter mot SPEC-D.6.1. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-D.5.4]** `dl_mesh(model, ptr)` läser 72 byte vid `ptr`: matrisen `m[12]: f32` rad för rad (3 × 4, från modellen till världen), `image: i32`, `tint[3]: f32`, `gloss: f32` och `flags: i32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-D.4.2; `E_DL_FULL` enligt SPEC-6.1.6, SPEC-9.3.2 och SPEC-D.4.3; `E_ARG` när byten inte ligger i modulens minne eller `model` inte är en levande modells id; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när ett tal i matrisen inte är ändligt med belopp högst 2^20, när en kanal i `tint` inte ligger i 0–2 eller `gloss` inte i 0–1, eller när `flags` har en annan bit än 0, 1 och 2 satt. Ett anrop som returnerar ett fel lägger ingenting i listan.

### D.6 Opkoder för 3D-lagret

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x0A | `SCENE` | view[12], focal, cx, cy, near, far, sun_dir[3], sun[3], sky[3], ground[3], fog[3], fog_start, fog_full, fog_most, shadow_c[3], shadow_r, shadow_reach, clear[3]: f32 | 173 | 1.1 |
| 0x0B | `MESH` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8 | 72 | 1.1 |

- **[SPEC-D.6.1]** `SCENE` är opkod 0x0A med fälten ovan i den ordningen, little-endian, 173 byte med opkoden, och skapas bara av `dl_scene`. `view` är 3 × 4, rad för rad, från världen till ögat, vars x pekar åt höger, y uppåt och z framåt längs synlinjen; `focal` är de logiska pixlar som en enhet på avståndet 1 täcker och `(cx, cy)` den logiska punkt i fönstret där synlinjen träffar; ögat ser det som ligger från `near` till `far` längs synlinjen. `sun_dir` pekar mot solen, och `sun`, `sky`, `ground` och `fog` är färger. Varje värde är ett ändligt tal med belopp högst 2^20, och därtill gäller: `focal > 0`, `2^-20 ≤ near < far`, att `sun_dir` inte är nollvektorn, att varje kanal i `sun`, `sky`, `ground` och `fog` ligger i 0–2 och i `clear` i 0–1, att `0 ≤ fog_start < fog_full` och `0 ≤ fog_most ≤ 1`, och att `shadow_r` och `shadow_reach` är minst 2^-20.
- **[SPEC-D.6.2]** `MESH` är opkod 0x0B med fälten ovan i den ordningen, little-endian, 72 byte med opkoden, och skapas bara av `dl_mesh`: modellens id, matrisen, bildens resurs (0: ingen), färgtonen, glansen och flaggorna, som `dl_mesh` prövade dem. `flags` bit 0 är `olyst`, bit 1 `kastar skugga` och bit 2 `tar emot skugga`.
- **[SPEC-D.6.3]** Den som ritar litar inte på listan: inget lager ritas när listans `SCENE` och `MESH` inte står som SPEC-D.4.2 säger, är fler än SPEC-D.4.3 tillåter eller har ett värde som bryter mot SPEC-D.6.1; och en `MESH` ritas inte när dess modell inte finns hos den som ritar, när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när ett värde bryter mot SPEC-D.5.4. Listans övriga opkoder ritas ändå.

### D.7 Hur lagret ritas

Lagret ritas i fönstrets fysiska pixlar. Hur reglerna nedan ska läsas, och hur nära dem en implementation ska ligga, säger SPEC-D.7.7.

- **[SPEC-D.7.1]** En punkt `p` i modellen hamnar i världen som `m · (p, 1)` och i ögat som `e = view · (m · (p, 1), 1)`, och i fönstret i fysiska pixlar på `x = s · (cx + focal · e.x / e.z)` och `y = s · (cy − focal · e.y / e.z)`, där `s` är skalan (SPEC-6.3.1). Trianglar klipps mot `near ≤ e.z ≤ far` innan de projiceras, och båda sidorna av varje triangel ritas. Klippningen går först mot `near` och sedan mot `far` och behåller hörnens ordning (Sutherland–Hodgman): en ny punkt mellan hörnen `a` och `b` är `a + (b − a)·t` med `t = (gräns − a.z) / (b.z − a.z)`, för alla värden som hörnen bär, och polygonen `p0 … pk` ritas som trianglarna `(p0, pi, pi+1)`. Trianglarna ritas i listans ordning, och inom en `MESH` i indexens ordning.
- **[SPEC-D.7.2]** Varje pixel har fyra prover, på (6, 14), (14, 10), (2, 6) och (10, 2) sextondels pixlar från pixelns övre vänstra hörn: GL:s vanliga mönster för fyra prover, räknat i ett fönster där y växer nedåt. Ett prov täcks av en triangel när det ligger inom den eller på en vänster- eller överkant (topp-vänster-regeln). Provets djup är GL:s, `(far + near) / (far − near) − 2 · far · near / ((far − near) · e.z)`, linjärt i fönstret, och ett prov som triangeln täcker vinner den bara när dess djup där är mindre än det provet redan har; vid lika djup behåller provet den triangel som ritades först. Färgen räknas en gång per pixel och triangel, i pixelns mitt, med hörnens värden interpolerade perspektivriktigt, också när mitten ligger utanför triangeln, och läggs i proverna som triangeln täcker och vinner. Varje provs färg avrundas till 8 bitar per kanal, `⌊c · 255 + ½⌋`, och pixeln får `(a + b + c + d + 2) / 4` av sina fyra prover, per kanal i heltal; prover som ingen triangel vinner har `clear`.
- **[SPEC-D.7.3]** Bilden läses upprepad och trilinjärt, utan sin alfa: `(u, v) = (0, 0)` är det övre vänstra hörnet av bildens övre vänstra punkt, `u` växer åt höger och `v` nedåt, och punkt `(i, j)` i en storlek med sidan `n` har sin mitt i `((i + ½) / n, (j + ½) / n)`. En `MESH` utan bild (`image` 0) räknas som en bild som är vit överallt. Klienten gör bildens mindre storlekar ned till 1 × 1, och varje punkt i en mindre storlek är `(a + b + c + d + 2) / 4` av 2 × 2 punkter i den större, per kanal i heltal. Storleken väljs med `λ = log2 ρ`, där `ρ` är den största av längderna av derivatorna av `(u · sida, v · sida)` med avseende på fönstrets x och y i pixelns mitt: med bilden själv som storlek 0 och varje mindre som nästa nummer läses storlek 0 när `λ ≤ 0`, den minsta storleken när `λ` är lika med eller större än dess nummer, och däremellan storlek `⌊λ⌋` med vikten `1 − (λ − ⌊λ⌋)` och nästa storlek med vikten `λ − ⌊λ⌋`. En kanals byte `b`, i bilden som i ett hörns färg, är talet `b / 255`, utan omräkning från sRGB.
- **[SPEC-D.7.4]** Ljuset per pixel räknas med `l` = `sun_dir` normerad, `n` hörnets normal gånger kofaktormatrisen av matrisens övre 3 × 3 (med omvänt tecken när determinanten är negativ, alltså matrisens inversa transponat gånger determinantens belopp), interpolerad perspektivriktigt och normerad i pixeln, och `h` halvvägen mellan `l` och den normerade riktningen från punkten i världen mot ögat, som ligger i `−Rᵀ·t` när `view` är `[R | t]` (dess tre första kolumner och den fjärde): `färg = bas · (sky · (½ + ½·n.y) + ground · (½ − ½·n.y) + sun · max(0, n·l) · S) + sun · gloss · max(0, n·h)^(8 + 120·gloss) · S`, där `bas` är hörnets färg gånger bildens gånger `tint`, och solens två termer bara räknas där `n·l > 0`. En normal eller en halvväg med längden 0 förblir 0 när den normeras. En `olyst` `MESH` får `bas`, utan ljus och skugga.
- **[SPEC-D.7.5]** Skuggan `S` kommer ur en skuggkarta om 2048 × 2048 texlar, ritad före lagret, av alla `MESH` som kastar skugga och inte är `olysta`, sedda från solen: kartan står vinkelrätt mot `sun_dir`, med sin uppåtriktning mot världens y (och sin högerriktning längs världens x när solen står rakt ovanför eller under), täcker `±shadow_r` kring `shadow_c` och når `±shadow_reach` längs solen, och har det närmaste djupet per texel, med ett prov i texelns mitt och topp-vänster-regeln (SPEC-D.7.2) tillämpad i kartans egna koordinater, där raderna räknas uppåt från kartans nederkant: en överkant är där en vågrät kant med triangeln mot de högre raderna. För en pixel flyttas punkten `2,8 · shadow_r / 2048` längs normalen, och `S` är andelen av de 3 × 3 texlarna kring punktens texel, där en granne utanför kartan ersätts av den närmaste texeln i den, vars djup är minst punktens djup minus `shadow_reach / 1000`, där djup räknas längs solens riktning från solens sida. En punkt utanför kartan, eller i en `MESH` som inte tar emot skugga, har `S = 1`.
- **[SPEC-D.7.6]** Dimman: med `d = e.z` blir färgen `färg + (fog − färg) · t`, där `t = clamp((d − fog_start) / (fog_full − fog_start), 0, 1) · fog_most`, också för en `olyst` `MESH`. Varje kanal kläms sedan till 0–1.
- **[SPEC-D.7.7]** Referensen är reglerna i D.7, som där inget annat sägs är skrivna i reella tal och inte föreskriver någon ordning i räkningen: konformansens guldbilder för lagret är ritade efter dem. Hur nära reglerna en implementation av lagret ska ligga, till exempel ett grafikkort, är inte en del av ABI:t och står i SPEC-11.3.3; listans 2D-del ovanpå gäller som utan lager.
- **[SPEC-D.7.8]** Ett fönster som inte ritar lagret på ett grafikkort får lämna det oritat när det är för tungt för processorn. Lagrets yta fylls då med `clear`, och allt annat sker som om lagret hade ritats: listans övriga opkoder ritas eller kapas som SPEC-D.4.1 säger, och budgeten räknas och redovisas för sidan likadant. När ett lager är för tungt är klientens eget mått och inte en del av ABI:t (SPEC-11.3.4). Headless-rendering och konformanssviten ritar alltid lagret.

## Bilaga E: ABI 1.2

Tillägg till ABI 1.1 enligt SPEC-5.3.5 och SPEC-D.1.2: nya nummer, inga ändrade. §5, bilaga A, C och D står
orörda och gäller fullt ut i en 1.2-klient, utom där en mening här säger att något gäller annorlunda medan
musen är låst. Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`. Hotanalys:
`docs/reviews/hotanalys-muslasning.md`. Bilagan fryses med den första klient som släpps med `abi_version()`
102 (SPEC-E.1.2); statusraden överst säger vilken release det är.

### E.1 Version

- **[SPEC-E.1.1]** ABI 1.2 är ABI 1.1 med tilläggen i den här bilagan: en 1.2-klient returnerar 102 från `abi_version()` och ger `abi_minor` 2 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 eller 1.1 är ändrad eller borttagen.
- **[SPEC-E.1.2]** ABI 1.2 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C och D inte ändras sedan ABI 1.0 och 1.1 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### E.2 Muslåsning

En sida kan be om att musen låses: pekaren döljs och hålls kvar, och sidan får musens rörelse i stället för
pekarens plats. Det är vad ett spel där man ser sig om med musen behöver.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 38 | `pointer_lock(on: i32) -> i32` | `(i32) -> i32` | 1.2 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 11 | `POINTER_LOCK` | 1 låst, 0 släppt | varför den släpptes | – | – | 1.2 |
| 12 | `POINTER_DELTA` | dx × 100 | dy × 100 | knappar | modifierare | 1.2 |

| Värde | `b` i `POINTER_LOCK` med `a = 0` |
| --- | --- |
| 0 | sidan släppte låset, eller bad om det och släppte det igen innan det gavs |
| 1 | användaren släppte det med Escape |
| 2 | klienten tog tillbaka musen: fönstret tappade fokus, fliken doldes eller byttes, eller klienten frågar användaren om något |
| 3 | låset kan inte ges nu |
| 4 | låset kan inte ges i den här klienten |

- **[SPEC-E.2.1]** `pointer_lock` är ny i 1.2 med signaturen ovan, den trettioåttonde importen i förteckningen, och kräver ingen capability. Den är ett undantag från SPEC-2.1.4, som en skrivning till urklippet under en kopieringsgest (SPEC-8.2.4): låset döljer och håller kvar systemets pekare, men bara över sidans fönster, bara efter ett tryck som användaren gjorde i sidan, och användaren kommer alltid ur det (SPEC-E.2.4). Ett tryck är ett `POINTER_DOWN` eller ett `KEY_DOWN` som inte är en upprepning; ett släpp av en knapp eller tangent är inget tryck. Importen prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `on` inte är 0 eller 1; med `on = 1`, när musen inte är låst och ingen begäran väntar, `E_GESTURE` när instansen inte har fått ett tryck inom 1 s enligt värdens klocka, eller när dess senaste tryck kom före det senaste släppet med `b` 1 eller 2. Annars returnerar den 0, och det betyder att begäran är lämnad till klienten, inte att musen är låst: svaret kommer som `POINTER_LOCK` (SPEC-E.2.2).
- **[SPEC-E.2.2]** En begäran med `on = 1` när musen inte är låst och ingen begäran väntar får exakt ett svar: `POINTER_LOCK` med `a = 1` när musen är låst för sidan, med `a = 0` och `b = 3` när musen inte kan låsas nu (fliken visas inte i ett fönster som har fokus, klienten väntar på ett svar från användaren, eller begäran håller inte klientens prövning enligt SPEC-E.2.7), och med `a = 0` och `b = 4` när klienten inte kan låsa musen alls. `on = 0` när musen är låst eller en begäran väntar ger `POINTER_LOCK` med `a = 0` och `b = 0` direkt efter anropet, och en begäran som väntar får då inget annat svar. Ett anrop som inte ändrar något, `on = 1` när musen är låst eller en begäran väntar och `on = 0` när ingetdera gäller, returnerar 0 och ger ingen händelse. Musen låses aldrig för en sida som inte har bett om det.
- **[SPEC-E.2.3]** Medan musen är låst döljer klienten pekaren och håller den i fönstret, och sidan får musens rörelse som `POINTER_DELTA`: `a` och `b` är rörelsen åt höger och nedåt sedan förra `POINTER_DELTA`, gånger 100 och avrundad till heltal, i klientens eget mått (SPEC-11.3.5); `c` är knapparna som hålls och `d` modifierarna, som i `POINTER_MOVE`. Rörelsen levereras som en enda `POINTER_DELTA` omedelbart före nästa `vy_frame`, som klienten då kör, och ingen när summan är noll; utan lås levereras ingen. `POINTER_MOVE` och `POINTER_LEAVE` levereras inte, `POINTER_DOWN` och `POINTER_UP` bär sidans mitt, bredden och höjden delade med två, och ett `POINTER_DOWN` flyttar inte fokus. Klick går bara till sidan: klientens egen yta tar inga klick medan musen är låst. `SCROLL` levereras som förut.
- **[SPEC-E.2.4]** Användaren kommer alltid ur låset. Escape släpper det: tangenten och dess släpp är klientens och levereras inte till sidan, och sidan får `POINTER_LOCK` med `a = 0` och `b = 1`. Klienten släpper låset och ger `b = 2` när fönstret tappar fokus, när fliken döljs eller en annan flik visas, och innan den visar något som väntar på användarens svar. När sidan lämnas, laddas om eller stannar (SPEC-5.3.3) släpps låset utan händelse. Efter ett släpp med `b` 1 eller 2 krävs ett nytt tryck för att låsa igen (SPEC-E.2.1).
- **[SPEC-E.2.5]** Medan musen är låst visar klienten i sin egen yta (SPEC-9.6.1), som sidan inte kan rita över, att musen är låst och att Escape släpper den.
- **[SPEC-E.2.6]** Medan musen är låst levereras Tab och Skift+Tab till sidan som `KEY_DOWN` och `KEY_UP` och flyttar inte fokus. I övrigt gäller SPEC-10.3.1: efter släppet flyttar Tab fokus som förut.
- **[SPEC-E.2.7]** En klient som kör sidan i en egen process låser musen bara när den process som har fönstret själv har prövat begäran: att den har levererat ett tryck (SPEC-E.2.1) till sidan inom 1 s och efter det senaste släppet med `b` 1 eller 2, att fliken visas, att fönstret har fokus och att inget väntar på användarens svar. En begäran som inte håller prövningen får `b = 3`. En flikprocess kan be om lås men inte ge sig själv det.
- **[SPEC-E.2.8]** En klient utan mus, som headless-rendering och konformanssviten, svarar på `pointer_lock` som SPEC-E.2.1 och SPEC-E.2.2 säger och ger `POINTER_LOCK` med `a = 1` före nästa händelse eller `vy_frame`; musens rörelse är då fallets egna `POINTER_DELTA`, som levereras som SPEC-E.2.3 säger, och fallets Escape släpper låset som SPEC-E.2.4 säger. Samma fall ger samma display list.

## Bilaga F: ABI 1.3

Tillägg till ABI 1.2 enligt SPEC-5.3.5, SPEC-D.1.2 och SPEC-E.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D
och E står orörda och gäller fullt ut i en 1.3-klient. Bilagan gäller ABI:ts minor-version, den som står i
manifestets `abi`. Hotanalyser: `docs/reviews/hotanalys-ljud.md` och `docs/reviews/hotanalys-tangenter-under-las.md`.
Bilagan fryses med den första klient som släpps
med `abi_version()` 103 (SPEC-F.1.2); statusraden överst säger vilken release det är.

### F.1 Version

- **[SPEC-F.1.1]** ABI 1.3 är ABI 1.2 med tilläggen i den här bilagan: en 1.3-klient returnerar 103 från `abi_version()` och ger `abi_minor` 3 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0, 1.1 eller 1.2 är ändrad eller borttagen.
- **[SPEC-F.1.2]** ABI 1.3 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D och E inte ändras sedan ABI 1.0, 1.1 och 1.2 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### F.2 Ljud

| Nr | Import | Signatur | Från |
| --- | --- | --- | --- |
| 39 | `snd_sample(ptr: i32, len: i32, rate: i32) -> i32` | `(i32, i32, i32) -> i32` | 1.3 |
| 40 | `snd_drop(sound: i32) -> i32` | `(i32) -> i32` | 1.3 |
| 41 | `snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | 1.3 |

- **[SPEC-F.2.1]** `snd_sample`, `snd_drop` och `snd_play` är nya i 1.3 med signaturerna ovan, den trettionionde till fyrtioförsta importen i förteckningen, och kräver ingen capability. De är ett undantag från SPEC-2.1.4, som muslåsningen (SPEC-E.2.1): en sida hörs bara efter ett tryck som användaren gjorde i den (SPEC-F.2.5), bara medan dess flik visas i ett fönster som har fokus (SPEC-F.2.6), summan av det den spelar blir aldrig starkare än klientens egen ljudstyrka (SPEC-F.2.7), och användaren kan alltid tysta den (SPEC-F.2.8). Ljud är inte en del av display-listan: SPEC-2.1.5 gäller listan som förut, och en lista som ritas igen spelar ingenting.
- **[SPEC-F.2.2]** `snd_sample(ptr, len, rate)` gör ett ljud av `len` byte vid `ptr`: en kanal, `len / 2` prover om 16 bitar med tecken, little-endian, som i sin egen takt spelas med `rate` prover i sekunden. Den prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `len` är under 2, udda eller över 4 MiB (utan kopia), när `rate` inte är 8 000–48 000, eller när byten inte ligger i modulens minne; `E_QUOTA` när instansen har 256 levande ljud, när ljudens `len` tillsammans skulle gå över 16 MiB eller när instansen redan har fått id 2^31 − 1 (utan kopia); annars ljudets id. Instansens första ljud får id 1 och varje nytt ljud ett högre än det förra, så ett id är ett positivt tal som inget ljud i instansen har haft förut.
- **[SPEC-F.2.3]** `snd_drop(sound)` returnerar 0 och släpper ljudet när `sound` är ett levande ljuds id, och annars `E_ARG`. Ett släppt id blir aldrig levande igen, och det som spelas av ljudet tystnar.
- **[SPEC-F.2.4]** `snd_play(sound, left, right, pitch)` spelar ljudet en gång från början: `left` och `right` är styrkan i vänster och höger kanal i tusendelar av ljudets egen, 0–1 000, och `pitch` takten i tusendelar av ljudets egen, 250–4 000. Den prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `sound` inte är ett levande ljuds id eller ett av talen ligger utanför sitt intervall; `E_GESTURE` enligt SPEC-F.2.5; `E_QUOTA` när sidan redan har fått 0 från 64 `snd_play` sedan dess senaste `vy_frame` började, eller sedan sidan laddades om ingen har börjat; annars 0. En spelning har inget handtag: den tar slut när ljudet gör det, eller tystnar enligt SPEC-F.2.3 och SPEC-F.2.6.
- **[SPEC-F.2.5]** `snd_play` ger `E_GESTURE` tills användaren har gjort ett tryck i sidan (SPEC-E.2.1: ett `POINTER_DOWN`, eller ett `KEY_DOWN` som inte är en upprepning) sedan sidan laddades. Efter en omladdning krävs ett nytt.
- **[SPEC-F.2.6]** Högst 32 av en sidas spelningar ljuder samtidigt; en spelning till tystar den som har ljudit längst. En sida hörs bara medan dess flik visas i ett fönster som har fokus: allt den spelar tystnar när fliken döljs eller en annan flik visas, när fönstret tappar fokus och när sidan lämnas, laddas om eller stannar (SPEC-5.3.3), och det som har tystnat fortsätter aldrig. En `snd_play` medan fliken inte hörs prövas som SPEC-F.2.4 säger och spelar ingenting.
- **[SPEC-F.2.7]** Hur spelningarna blandas och hörs är klientens eget mått och inte en del av ABI:t (SPEC-11.3.6): hur ett ljud räknas om till enhetens takt, tiden från anropet till högtalaren, hur stark klientens egen ljudstyrka är och hur summan av det en sida spelar hålls inom den. En klient utan ljudenhet, som headless-rendering och konformanssviten, svarar på importerna som den här bilagan säger och spelar ingenting. Svaren beror bara på sidans egna anrop, på när dess `vy_frame` börjar (SPEC-F.2.4) och på SPEC-F.2.5: en sida som inte hörs, en som användaren har tystat och en i en klient utan ljudenhet får samma svar som en som hörs, och samma fall ger samma följd av svar.
- **[SPEC-F.2.8]** Medan något av en sidas spelningar ljuder visar klienten det i sin egen yta (SPEC-9.6.1), som sidan inte kan rita över, och användaren kan där tysta fliken och låta den höras igen; så länge en flik som visas är tystad visar klienten det, också när ingenting spelas. En tystad fliks spelningar börjar, räknas (SPEC-F.2.6) och tar slut som om de hördes, och det gör också spelningarna i en klient där ingenting hörs: en spelning tar slut när den tid ljudet tar i spelningens takt (SPEC-F.2.4) har gått på klientens klocka.
- **[SPEC-F.2.9]** En klient som kör sidan i en egen process öppnar ljudenheten i den process som har fönstret, och den processen litar inte på vad en flikprocess skickar. Den tar inte emot ett ljud som inte håller längden, takten, antalet och summan i SPEC-F.2.2 eller som har ett id den redan har, och inte en spelning av ett ljud den inte har, med tal utanför intervallen i SPEC-F.2.4, från en flik som inte hörs (SPEC-F.2.6) eller i en sida som den inte själv har lämnat ett tryck till (SPEC-F.2.5); den låter högst 32 av en fliks spelningar ljuda (SPEC-F.2.6). En sida har ingen import som når en ljudenhet: den kan bara be om ljud och spelningar.

### F.3 Tangenter medan musen är låst

- **[SPEC-F.3.1]** Medan musen är låst (SPEC-E.2.3) är en tangent som trycks tillsammans med Ctrl sidans om samma tangent utan Ctrl är det: den levereras som `KEY_DOWN` och `KEY_UP` med modifierarbiten för Ctrl, och klienten gör inget eget av den, vad den än gör av tangenten med Ctrl utan lås: inget kommando, ingen inklistring och ingen kopieringsgest (SPEC-8.2.4). Ctrl-tangenterna själva (USB HID 224 och 228) levereras som andra tangenter. En tangent som är klientens utan Ctrl är det också med Ctrl, som Escape, som släpper låset (SPEC-E.2.4). Ett undantag finns: ett tryck med Ctrl på den tangent som då tystar fliken i klienten (SPEC-F.2.8) är klientens och levereras inte. Vad klienten gör av en tangent när låset är släppt säger den här meningen inget om.

## Bilaga G: ABI 1.4

Tillägg till ABI 1.3 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2 och SPEC-F.1.2: nya nummer, inga ändrade. §5,
bilaga A, C, D, E och F står orörda och gäller fullt ut i en 1.4-klient. Bilagan gäller ABI:ts minor-version,
den som står i manifestets `abi`. Hotanalys: `docs/reviews/hotanalys-identitet-2.md`. Bilagan fryses med den
första klient som släpps med `abi_version()` 104 (SPEC-G.1.2); statusraden överst säger vilken release det är.

### G.1 Version

- **[SPEC-G.1.1]** ABI 1.4 är ABI 1.3 med tilläggen i den här bilagan: en 1.4-klient returnerar 104 från `abi_version()` och ger `abi_minor` 4 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0, 1.1, 1.2 eller 1.3 är ändrad eller borttagen.
- **[SPEC-G.1.2]** ABI 1.4 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D, E och F inte ändras sedan ABI 1.0 till 1.3 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### G.2 Identitet

En sida kan be klienten intyga för sidans server vem användaren är. Användaren har sin identitet i klienten
(`docs/identitet/README.md`): en nyckel, och ett certifikat från en ID-tjänst som säger vems den är. Sidan får
aldrig nyckeln, bara ett intyg som gäller för just den sajten och just den frågan.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 42 | `id_sign(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.4 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 21 | `ID_SIGNED` | begärans id | 0, eller en felkod | ptr | len | 1.4 |

| Id | Capability | Från |
| --- | --- | --- |
| 7 | `identity` | 1.4 |

- **[SPEC-G.2.1]** `identity` är en capability som är ny i 1.4: ett manifest med `abi` 1.4 eller senare får begära den som `identity` {} (SPEC-8.2.5), och dess id i `CAPABILITY` är 7. Den beviljas aldrig utan fråga: klienten frågar användaren första gången sidan begär ett intyg (SPEC-G.2.2), i sin egen rad, där adressen annars står och ingen sida ritar, säger vilken sajt som frågar (ett namn som är för långt för raden visas som SPEC-11.3.8 säger) och vad sajten får veta (kontots namn, kontots nummer och att en ID-tjänst går i god för det; allt intyget bär står i SPEC-G.2.4), och minns svaret för sidans origin (SPEC-9.5.1) tills användaren tar tillbaka det (SPEC-G.2.6). Frågan ställs också när ingen identitet finns i klienten, och kan då besvaras med nej eller med att användaren loggar in och sedan får frågan: ett nej sparas och gäller lika vem som än ger det, så att ett nej inte säger sidan om användaren har en identitet. Ett ja gäller origin, inte en viss version av sidan.
- **[SPEC-G.2.2]** `id_sign(ptr, len)` är ny i 1.4 med signaturen ovan, den fyrtioandra importen i förteckningen: de `len` byten vid `ptr` är frågan från sidans server. Den är ett undantag från SPEC-5.3.1, eftersom `identity` aldrig är beviljad före det första svaret: en sida vars manifest begär `identity` får anropa importen innan användaren har svarat, och det är anropet som får klienten att fråga. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` när manifestet inte begär `identity`, när sidan körs i begränsat läge och inte får frågas om (SPEC-G.2.7), eller när användaren har svarat nej för origin; `E_ARG` när `len` är 0 eller över 1 024, eller byten inte ligger i modulens minne; `E_RATE` när en av instansens begäranden väntar på sitt svar, vilket den gör tills `ID_SIGNED` för den har lämnats till `vy_event`, eller instansen har fått 30 id den senaste minuten enligt värdens klocka; `E_GESTURE` när klienten skulle behöva fråga användaren något för att svara (om sidan får veta vem användaren är, eller vem användaren är) och instansen inte har ett oanvänt tryck inom 1 s; annars begärans id. Ett tryck är här ett `POINTER_DOWN` eller ett `KEY_DOWN` som inte är en upprepning, levererat till instansen som den händelsen. Tab är aldrig ett tryck: inte när värden konsumerar den (SPEC-10.3.1), och inte heller när sidan får den medan musen är låst (SPEC-E.2.6). Ett tryck räcker till en begäran som användaren måste frågas om, och är sedan använt. Instansens första begäran får id 1 och varje ny ett högre än den förra.
- **[SPEC-G.2.3]** En begäran som fått ett id får exakt ett svar, `ID_SIGNED` med begärans id i `a`. Med `b = 0` är `c` och `d` pekare och längd för intyget, byte som värden har lagt i modulens minne genom `vy_alloc` och som gäller tills hanteraren returnerar, som för `TEXT_INPUT`. Med `b = E_DENIED` blev det inget intyg: användaren svarade nej på frågan, tog tillbaka sitt ja eller loggade ut innan svaret kom, eller så fick klienten inte fråga (SPEC-G.2.5). Med `b = E_NET` hade identitetens certifikat gått ut och klienten fick inget nytt: tjänsten gick inte att nå, eller gav inget. Det är aldrig användarens nej. Med `b = E_OOM` gav modulens `vy_alloc` ingen plats för intyget: det är ett undantag från SPEC-5.1.6, som annars släpper händelsen, för att begäran ska få sitt enda svar. Med en felkod är `c` och `d` 0. En sida som lämnas eller laddas om får inget svar på det som väntade.
- **[SPEC-G.2.4]** Intyget gäller sidans origin och frågan, och ingenting annat: det säger att klienten med identitetens nyckel svarade sidan vid den origin på den frågan, aldrig att användaren har sett eller godkänt vad frågan innehåller. Dess fyra första byte säger formatet; en 1.4-klient ger `VYA1`: `"VYA1"`, certifikatets längd i två byte, certifikatet, och 64 byte Ed25519-signatur med identitetens nyckel över `"vy-id assert 1"` och en nollbyte, originens längd i en byte, origin, frågans längd i två byte, frågan, och SHA-256 av certifikatet. Certifikatet är `"VYC1"`, en nivå (en byte), kontots nummer (16 byte), identitetens publika nyckel (32 byte), när det utfärdades och när det går ut (sekunder sedan 1970, åtta byte vardera), kontots namn (3 till 20 tecken ur `a`–`z`, `0`–`9` och `_`, det första en bokstav) och tjänstens värd (vardera med längden i en byte först), och 64 byte Ed25519-signatur med tjänstens nyckel över `"vy-id cert 1"`, en nollbyte och certifikatet före signaturen. Tal är little-endian. Origin är `vy://` följt av den värd och port klienten hämtade sidan från, värden med små bokstäver och porten utelämnad när den är 443: aldrig en adress sidan själv uppger. Intyget bär alltså mer än frågan till användaren räknar upp (SPEC-G.2.1): också identitetens publika nyckel, nivån och certifikatets två tider.
- **[SPEC-G.2.5]** Identitetens nyckel finns bara i den process som har fönstret. En klient som kör sidan i en egen process låter flikprocessen be om ett intyg men aldrig göra ett. Innan fönstrets process frågar användaren något prövar den själv: att den har levererat ett tryck (SPEC-G.2.2) till sidan inom 1 s, ett som användaren gjorde och som inte redan har lett till en fråga; att fliken visas; att fönstret har fokus; och att ingen annan fråga väntar på användarens svar. En begäran som inte håller prövningen får `E_DENIED` (SPEC-G.2.3), och inget sparas. Fönstrets process räknar också själv sidans begäranden och svarar `E_DENIED` (SPEC-G.2.3) på den som går över 30 på en minut (SPEC-G.2.2). Frågan ställs i klientens egen rad (SPEC-9.6.1), där ingen sida någonsin ritar. Den visas inte medan användaren skriver en adress i raden eller medan inloggningen ligger över raden, och ett ja räknas först när frågan har stått framme en stund utan avbrott (SPEC-11.3.8): aldrig det tryck som fick fram den, och aldrig ett tryck i det ögonblick den kommer tillbaka. Inloggningen öppnas bara från den raden, från frågan eller från klientens egen knapp, och sker i klientens egen yta, där ingen sida någonsin ritar: ett lösenord skrivs aldrig i en sidas yta, och inte heller där en sida kan rita när inloggningen inte visas. Intyget görs för den origin fönstrets process själv hämtade sidan från.
- **[SPEC-G.2.6]** Så länge en sida har `identity` beviljad visar klienten det i sin egen yta bland det sidan har fått (SPEC-9.2.1), och användaren kan där ta tillbaka det: sidan frågas sedan om som första gången. På samma plats kan användaren ändra ett sparat nej, och klienten ställer då frågan igen; platsen ger aldrig något utan frågan. Varje öppen sida med samma origin får `CAPABILITY` med `a = 7` och `b = 1` när den beviljas och `b = 0` när den tas tillbaka, och klienten visar det för var och en av dem. Ett ja gäller det konto det gavs för: när användaren loggar ut ur klienten tas `identity` tillbaka från varje sida och varje sparat ja glöms, och ett annat konto i klienten har inget ja.
- **[SPEC-G.2.7]** I begränsat läge (SPEC-7.4.3) beviljas `identity` aldrig, utom för en sida som SPEC-7.4.7 gäller: den frågas om som annars (SPEC-G.2.1), klienten säger då i frågan att utgivaren inte är bekräftad, och svaret gäller origin och hela nyckeln tillsammans och sparas så, som för `net`.
- **[SPEC-G.2.8]** En klient utan användare, som headless-rendering och konformanssviten, svarar på `id_sign` som den här bilagan säger med den identitet och det svar fallet anger: ett fall kan ange en identitet (kontots namn och nummer, identitetens nyckel, certifikatets tider och nivå, 1 när fallet inte anger någon, tjänstens värd och nyckel), den origin sidan räknas som hämtad från, skriven som i SPEC-G.2.4, och om användaren svarar ja eller nej på frågan. Utan identitet är svaret nej. Svaret kommer före nästa händelse eller frame, också på en begäran som sidan gör medan den tar emot ett svar. Efter ett ja får sidan `CAPABILITY` (SPEC-G.2.6) och sedan intyget, och frågas inte igen; efter ett nej får den `E_DENIED`, också från `id_sign` därefter, lika med och utan identitet. Samma fall ger samma intyg, byte för byte.

## Bilaga H: ABI 1.5

Tillägg till ABI 1.4 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2 och SPEC-G.1.2: nya nummer, inga
ändrade. §5, bilaga A, C, D, E, F och G står orörda och gäller fullt ut i en 1.5-klient. Bilagan gäller ABI:ts
minor-version, den som står i manifestets `abi`. Hotanalys: `docs/reviews/hotanalys-ljus-och-glas.md`. Bilagan
fryses med den första klient som släpps med `abi_version()` 105 (SPEC-H.1.2); statusraden överst säger vilken
release det är.

### H.1 Version

- **[SPEC-H.1.1]** ABI 1.5 är ABI 1.4 med tilläggen i den här bilagan: en 1.5-klient returnerar 105 från `abi_version()` och ger `abi_minor` 5 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0, 1.1, 1.2, 1.3 eller 1.4 är ändrad eller borttagen.
- **[SPEC-H.1.2]** ABI 1.5 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D, E, F och G inte ändras sedan ABI 1.0 till 1.4 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### H.2 Ljus, glas och en bild i linjärt ljus

3D-lagret (bilaga D) får tre opkoder: punktljus som lyser upp det som ligger nära dem (eld, en
mynningsflamma, en smäll), glas som det bakom syns igenom eller som lyser över det bakom (rök, eld, en
ruta), och en bild i linjärt ljus med glöd och en filmisk tonkurva. Ingen av dem kräver en capability, och
inget i bilaga D ändras: en lista utan dem ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 43 | `dl_look(ptr: i32) -> i32` | `(i32) -> i32` | 1.5 |
| 44 | `dl_light(ptr: i32) -> i32` | `(i32) -> i32` | 1.5 |
| 45 | `dl_glass(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 1.5 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x0C | `LOOK` | exposure, bloom, bloom_from, haze: f32 | 17 | 1.5 |
| 0x0D | `LIGHT` | at[3], color[3], reach: f32 | 29 | 1.5 |
| 0x0E | `GLASS` | model: u32; m[12]: f32; image: u16; tint[3], gloss, opacity: f32; flags: u8 | 76 | 1.5 |

- **[SPEC-H.2.1]** I en lista hör `LOOK`, `LIGHT` och `GLASS` till 3D-delen (SPEC-D.4.2) och står efter dess `SCENE` och `MESH`, i den här ordningen: högst en `LOOK`, sedan högst 16 `LIGHT`, sedan `GLASS`. `dl_look` ger `E_DL_STATE` när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE` eller `MESH`; `dl_light` när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK` eller `LIGHT`; `dl_glass` när listan inte har en `SCENE` eller när dess senaste opkod inte hör till 3D-delen. En `dl_mesh` efter någon av dem ger `E_DL_STATE` som SPEC-D.4.2 säger. Gränserna i SPEC-D.4.3 räknar varje `GLASS` som en `MESH`: högst 4 096 av dem tillsammans, och deras modellers trianglar och hörn tillsammans.
- **[SPEC-H.2.2]** `dl_look(ptr)` är ny i 1.5 med signaturen ovan, den fyrtiotredje importen i förteckningen, och läser 16 byte vid `ptr`: de fyra `f32` som `LOOK` har efter opkoden, i samma ordning. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-H.2.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, eller när inte `2^-20 ≤ exposure ≤ 64`, `0 ≤ bloom ≤ 1`, `0 ≤ bloom_from ≤ 64` och `0 ≤ haze ≤ 4`. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-H.2.3]** `dl_light(ptr)` är ny i 1.5 med signaturen ovan, den fyrtiofjärde importen i förteckningen, och läser 28 byte vid `ptr`: de sju `f32` som `LIGHT` har efter opkoden, i samma ordning. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-H.2.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 16 `LIGHT`; `E_ARG` när byten inte ligger i modulens minne, när ett värde inte är ett ändligt tal med belopp högst 2^20, när en kanal i `color` inte ligger i 0–64, eller när `reach` är under 2^-20. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-H.2.4]** `dl_glass(model, ptr)` är ny i 1.5 med signaturen ovan, den fyrtiofemte importen i förteckningen, och läser 76 byte vid `ptr`: matrisen `m[12]: f32` rad för rad (3 × 4, från modellen till världen), `image: i32`, `tint[3]: f32`, `gloss: f32`, `opacity: f32` och `flags: i32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-H.2.1; `E_DL_FULL` enligt SPEC-6.1.6, SPEC-9.3.2 och SPEC-H.2.1; `E_ARG` när byten inte ligger i modulens minne eller `model` inte är en levande modells id; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när ett tal i matrisen inte är ändligt med belopp högst 2^20, när en kanal i `tint` inte ligger i 0–64, `gloss` eller `opacity` inte i 0–1, eller när `flags` har en annan bit än 0, 1 och 2 satt. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-H.2.5]** `LOOK`, `LIGHT` och `GLASS` är opkoderna 0x0C, 0x0D och 0x0E med fälten ovan i den ordningen, little-endian, 17, 29 och 76 byte med opkoden, och skapas bara av `dl_look`, `dl_light` och `dl_glass`, med värdena som de prövade dem. I `GLASS` är `flags` bit 0 `olyst`, bit 1 `adderande` och bit 2 `tar emot skugga`.
- **[SPEC-H.2.6]** Den som ritar litar inte på listan: inget lager ritas när listans `LOOK`, `LIGHT` och `GLASS` inte står som SPEC-H.2.1 säger eller är fler än den tillåter, eller när ett värde i en `LOOK` eller `LIGHT` bryter mot SPEC-H.2.2 eller SPEC-H.2.3; och en `GLASS` ritas inte när dess modell inte finns hos den som ritar, när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när ett värde bryter mot SPEC-H.2.4. Listans övriga opkoder ritas ändå.
- **[SPEC-H.2.7]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `LOOK` och `LIGHT` med dess `SCENE`, före dess `MESH`, och dess `GLASS` efter dess `MESH`, i listans ordning. En `GLASS` som inte ryms ritas inte, och inte heller någon `GLASS` efter den eller någon av listans övriga opkoder, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3), som för en `MESH`.

### H.3 Hur ljuset, glaset och bilden ritas

Reglerna lägger till D.7 och gäller som den (SPEC-D.7.7): de är skrivna i reella tal, och hur nära dem en
implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-H.3.1]** Varje `LIGHT` lyser på varje `MESH` och `GLASS` som inte är `olyst`: till färgen i SPEC-D.7.4 läggs för varje ljus `color · w · (bas · max(0, n·l) + gloss · max(0, n·h)^(8 + 120·gloss))`, med `L = at − p` där `p` är punkten i världen, `d` längden av `L`, `l = L / d`, `h` halvvägen mellan `l` och den normerade riktningen från punkten mot ögat, och `w = max(0, 1 − (d / reach)^4)^2 / (1 + d^2)`; glansens term räknas bara där `n·l > 0`, och en riktning med längden 0 förblir 0 när den normeras (SPEC-D.7.4). Ett punktljus kastar ingen skugga.
- **[SPEC-H.3.2]** `GLASS` ritas efter listans alla `MESH`, i listans ordning och inom en `GLASS` i indexens ordning, som SPEC-D.7.1 och SPEC-D.7.2 säger för en `MESH`, med två skillnader: ett prov som triangeln täcker tar emot den när dess djup där är mindre än provets, men provets djup ändras inte; och provets färg `k` blir `c · a + k · (1 − a)`, eller för en `adderande` `GLASS` `k + c · a · (1 − t)`. Där är `c` färgen som SPEC-D.7.3 till SPEC-D.7.6 och SPEC-H.3.1 ger den och klämd som SPEC-D.7.6 säger, eller med `LOOK` som SPEC-H.3.3 säger; för en `adderande` `GLASS` räknas `c` utan dimman, som i stället minskar det som läggs till med `1 − t`, där `t` är dimmans andel (SPEC-D.7.6); och `a = opacity · α`, där `α` är bildens alfa, läst som bildens färg (SPEC-D.7.3) med `b / 255`, och 1 utan bild. En `GLASS` ritas inte i skuggkartan. Utan `LOOK` kläms provets nya färg till 0–1 och avrundas till 8 bitar per kanal (SPEC-D.7.2), med `k` provets färg som den står där; med `LOOK` kläms den som SPEC-H.3.3 säger.
- **[SPEC-H.3.3]** En lista med en `LOOK` ritar lagret i linjärt ljus. En kanals byte `b` i en bild och i ett hörns färg är då sRGB: med `x = b / 255` talet `x / 12,92` när `x ≤ 0,04045` och annars `((x + 0,055) / 1,055)^2,4`, för bilden räknat för varje punkt i varje storlek före den trilinjära läsningen (storlekarna görs av byten som SPEC-D.7.3 säger), medan bildens alfa och alla färger i `SCENE`, `LIGHT`, `tint` och `clear` är linjära som de står. Varje `MESH` och `GLASS` som inte är `olyst` får då också himlens spegling, som läggs till färgen i SPEC-D.7.4 före dimman, som ljusen i SPEC-H.3.1: `gloss · F · (sky · (½ + ½·r.y) + ground · (½ − ½·r.y))`, med `v` den normerade riktningen från punkten mot ögat, `r = 2·(n·v)·n − v` och `F = 0,04 + max(0, gloss − 0,04) · (1 − max(0, n·v))^5`, så att en matt yta inte speglar himlen ens i flacka vinklar. Dimmans färg (SPEC-D.7.6) i en pixel är då `fog + sun · haze · max(0, −v·l)^8`, med `l` som i SPEC-D.7.4. Ett provs färg kläms till 0–65 504, det största talet i 16 bitars flyttal, och inte till 0–1 som SPEC-D.7.6 säger, och avrundas inte (SPEC-D.7.2), och pixelns färg är `P = exposure · (k1 + k2 + k3 + k4) / 4` av färgerna `k1` till `k4` i dess fyra prover.
- **[SPEC-H.3.4]** Glöden: av `P` görs storlek 0, `B0 = max(0, P − bloom_from)` per kanal, och storlek 1 till 5, där storlek `k` har bredden `⌈W / 2⌉` och höjden `⌈H / 2⌉` av storlek `k − 1`:s bredd `W` och höjd `H`. I varje storlek räknas punkten `(i, j)` som pixeln: `i` kolumner från vänster och `j` rader uppifrån. Varje punkt `(i, j)` i storlek `k` är medelvärdet av punkterna `(2i, 2j)`, `(2i + 1, 2j)`, `(2i, 2j + 1)` och `(2i + 1, 2j + 1)` i storlek `k − 1`, där ett index utanför ersätts av det sista. Varje storlek `k` från 1 till 5 suddas sedan med vikterna `(1, 4, 6, 4, 1) / 16`, först längs raderna och sedan längs kolumnerna, med index utanför ersatta av det närmaste, till `Lk`. Pixeln `(x, y)` får `Q = P + bloom · G`, där `G` är medelvärdet över `k` av `Lk` läst bilinjärt i punkten `(X, Y) = ((x + ½) / 2^k − ½, (y + ½) / 2^k − ½)`: med `X` och `Y` först klämda till 0 till storlekens bredd respektive höjd minus 1, punkterna `(⌊X⌋, ⌊Y⌋)`, `(⌊X⌋ + 1, ⌊Y⌋)`, `(⌊X⌋, ⌊Y⌋ + 1)` och `(⌊X⌋ + 1, ⌊Y⌋ + 1)`, ett index utanför ersatt av det sista, vägda med `X − ⌊X⌋` och `Y − ⌊Y⌋`.
- **[SPEC-H.3.5]** Tonkurvan: varje kanal `q` av `Q` blir `y = clamp(q·(2,51·q + 0,03) / (q·(2,43·q + 0,59) + 0,14), 0, 1)` och sedan sRGB, `s = 12,92 · y` när `y ≤ 0,0031308` och annars `s = 1,055 · y^(1 / 2,4) − 0,055`, avrundat till 8 bitar, `⌊s · 255 + ½⌋`. Det är lagrets pixel; listans 2D-del ritas ovanpå som utan lager.

## Bilaga I: ABI 1.6

Tillägg till ABI 1.5 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2 och SPEC-H.1.2: nya
nummer, inga ändrade. §5, bilaga A, C, D, E, F, G och H står orörda och gäller fullt ut i en 1.6-klient.
Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`. Hotanalys:
`docs/reviews/hotanalys-motor-2.md`. Bilagan fryses med den första klient som släpps med `abi_version()` 106
(SPEC-I.1.2); statusraden överst säger vilken release det är.

### I.1 Version

- **[SPEC-I.1.1]** ABI 1.6 är ABI 1.5 med tilläggen i den här bilagan: en 1.6-klient returnerar 106 från `abi_version()` och ger `abi_minor` 6 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0, 1.1, 1.2, 1.3, 1.4 eller 1.5 är ändrad eller borttagen.
- **[SPEC-I.1.2]** ABI 1.6 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D, E, F, G och H inte ändras sedan ABI 1.0 till 1.5 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### I.2 Skugga i vrår, mjuka skuggor, skarpa bilder, solstrålar, bildens färg och ytor med relief

3D-lagret i linjärt ljus (bilaga H) får tre opkoder: `SHADE` säger hur ljuset faller (skugga i vrår och
hörn, hur mjuk solens skugga är, hur skarpt bilderna läses i flacka vinklar, och strålar från solen
förbi det som står i vägen), `GRADE` hur bilden färdigställs (mättnad, kontrast, värme, mörkare
hörn och skärpa), och `RELIEF` att en bild har en höjd i sin alfa som ytan ritas med (fogar, sprickor, ådring).
Ingen av dem kräver en capability, och inget i bilaga D eller H ändras: en lista utan dem ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 46 | `dl_shade(ptr: i32) -> i32` | `(i32) -> i32` | 1.6 |
| 47 | `dl_grade(ptr: i32) -> i32` | `(i32) -> i32` | 1.6 |
| 48 | `dl_relief(ptr: i32) -> i32` | `(i32) -> i32` | 1.6 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x0F | `SHADE` | ao_radius, ao_strength: f32; soft, sharp: u8; shafts: f32 | 15 | 1.6 |
| 0x10 | `GRADE` | saturation, contrast, warmth, vignette, sharpen: f32 | 21 | 1.6 |
| 0x11 | `RELIEF` | image: u16; depth: f32 | 7 | 1.6 |

- **[SPEC-I.2.1]** I en lista hör `SHADE`, `GRADE` och `RELIEF` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK` och `LIGHT` och före dess `GLASS`, i den här ordningen: högst en `SHADE`, sedan högst en `GRADE`, sedan högst 64 `RELIEF`, högst en för varje bild. De kräver en `LOOK`: `dl_shade` ger `E_DL_STATE` när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK` eller `LIGHT`; `dl_grade` när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT` eller `SHADE`; `dl_relief` när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE` eller `RELIEF`. En `dl_mesh`, `dl_look` eller `dl_light` efter någon av dem ger `E_DL_STATE` som SPEC-D.4.2 och SPEC-H.2.1 säger. Gränserna i SPEC-D.4.3 räknar inte `SHADE`, `GRADE` och `RELIEF`.
- **[SPEC-I.2.2]** `dl_shade(ptr)` är ny i 1.6 med signaturen ovan, den fyrtiosjätte importen i förteckningen, och läser 20 byte vid `ptr`: `ao_radius: f32`, `ao_strength: f32`, `soft: i32`, `sharp: i32` och `shafts: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-I.2.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, eller när inte `2^-20 ≤ ao_radius ≤ 16`, `0 ≤ ao_strength ≤ 1`, `0 ≤ soft ≤ 4`, `1 ≤ sharp ≤ 16` och `0 ≤ shafts ≤ 4`. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-I.2.3]** `dl_grade(ptr)` är ny i 1.6 med signaturen ovan, den fyrtiosjunde importen i förteckningen, och läser 20 byte vid `ptr`: de fem `f32` som `GRADE` har efter opkoden, i samma ordning. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-I.2.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, eller när inte `0 ≤ saturation ≤ 2`, `0,5 ≤ contrast ≤ 2`, `−1 ≤ warmth ≤ 1`, `0 ≤ vignette ≤ 1` och `0 ≤ sharpen ≤ 1`. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-I.2.4]** `dl_relief(ptr)` är ny i 1.6 med signaturen ovan, den fyrtioåttonde importen i förteckningen, och läser 8 byte vid `ptr`: `image: i32` och `depth: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-I.2.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `RELIEF`; `E_ARG` när byten inte ligger i modulens minne eller `image` är 0; `E_RESOURCE` när `image` inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när listan redan har en `RELIEF` för bilden, eller när inte `2^-20 ≤ depth ≤ 1`. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-I.2.5]** `SHADE`, `GRADE` och `RELIEF` är opkoderna 0x0F, 0x10 och 0x11 med fälten ovan i den ordningen, little-endian, 15, 21 och 7 byte med opkoden, och skapas bara av `dl_shade`, `dl_grade` och `dl_relief`, med värdena som de prövade dem.
- **[SPEC-I.2.6]** Den som ritar litar inte på listan: inget lager ritas när listans `SHADE`, `GRADE` och `RELIEF` inte står som SPEC-I.2.1 säger eller är fler än den tillåter, eller när ett värde i en `SHADE` eller `GRADE` bryter mot SPEC-I.2.2 eller SPEC-I.2.3; och en `RELIEF` gäller inte när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när dess `depth` bryter mot SPEC-I.2.4: bildens `MESH` ritas då utan relief. Listans övriga opkoder ritas ändå.
- **[SPEC-I.2.7]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `SHADE`, `GRADE` och `RELIEF` med dess `SCENE`, före dess `MESH`, som `LOOK` och `LIGHT` (SPEC-H.2.7).

### I.3 Hur förpasset, skuggan i vrår, strålarna, bilderna, reliefen och färgen ritas

Reglerna lägger till D.7 och H.3 och gäller som dem (SPEC-D.7.7): de är skrivna i reella tal, och hur nära
dem en implementation ska ligga står i SPEC-11.3.3. Ögats koordinater är de i SPEC-D.7.1, `view = [R | t]`
som i SPEC-D.7.4, `s` skalan och `(x, y)` en pixel, `x` kolumner från vänster och `y` rader uppifrån.

- **[SPEC-I.3.1]** En lista med en `SHADE` vars `ao_strength` eller `shafts` är över 0 ritar ett förpass innan lagret ritas: varje `MESH` som ritas (SPEC-D.4.1) och inte är `olyst`, i listans ordning, klippt och projicerad som SPEC-D.7.1 säger, med ett enda prov i varje pixels mitt, `(x + ½, y + ½)`, topp-vänster-regeln och djupet i SPEC-D.7.2 (ett prov vinner bara när djupet är mindre; vid lika djup behåller det den triangel som ritades först). En pixel som en triangel vinner har en yta: `z`, ögats `e.z` i triangeln i pixelns mitt, och `N`, normalen `n` i SPEC-D.7.4 i pixelns mitt i ögats koordinater, `normerad(R · n)`, med omvänt tecken när `N · P > 0`, där `P = (((x + ½) / s − cx) · z / focal, (cy − (y + ½) / s) · z / focal, z)` är ytans punkt i ögats koordinater. En pixel som ingen triangel vinner har ingen yta.
- **[SPEC-I.3.2]** Skuggan i vrår: med `ao_strength` över 0 får varje pixel med en yta talet `a = 1 − ao_strength · o / 16`, där `o` är antalet av de 16 punkterna `S_i` som är skymda, inom radien `r = min(ao_radius, z / 4)`, så att det som är nära ögat skuggas i sin egen skala. Med `A = (0, 1, 0)` när `|N.y| < 0,9` och annars `(1, 0, 0)`, `T = normerad(A × N)` och `B = N × T`, vinkeln `φ = 2π · m / 16` där `m` är talet nummer `4 · (y mod 4) + (x mod 4)` (från 0) i följden 0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5, `T' = T · cos φ + B · sin φ` och `B' = N × T'`, är `S_i = P + r · ℓ_i · (d_x · T' + d_y · B' + d_z · N)` för `i` från 0 till 15, med `q = (i + ½) / 16`, `α = 2,399963 · i`, `(d_x, d_y, d_z) = (√q · cos α, √q · sin α, √(1 − q))` och `ℓ_i = 0,1 + 0,9 · (((5 · i) mod 16 + ½) / 16)²`. En punkt `S` är skymd när `S.z ≥ near`, dess pixel `(⌊X⌋, ⌊Y⌋)`, med `X = s · (cx + focal · S.x / S.z)` och `Y = s · (cy − focal · S.y / S.z)`, ligger i fönstret och har en yta med djupet `z'`, och `S.z − z' > r / 50` och `z − z' < r`.
- **[SPEC-I.3.3]** Skuggan i vrår jämnas sedan ut: pixeln `(x, y)` med en yta får `A(x, y)`, medelvärdet av `a` i de pixlar `(x + i, y + j)`, `i` och `j` från −1 till 2, som ligger i fönstret, har en yta och vars djup `z'` uppfyller `|z' − z| ≤ z / 16`, pixeln själv medräknad. En pixel utan yta, och varje pixel när `ao_strength` är 0 eller listan saknar `SHADE`, har `A(x, y) = 1`. I en pixel av en `MESH` som inte är `olyst` multipliceras halvklotets term i SPEC-D.7.4, `sky · (½ + ½·n.y) + ground · (½ − ½·n.y)`, och himlens spegling i SPEC-H.3.3 med `A(x, y)`; en `GLASS` får ingen skugga i vrår.
- **[SPEC-I.3.4]** Mjuka skuggor: med en `SHADE` vars `soft` är `k ≥ 1` räknas `S` i SPEC-D.7.5 i stället ur de `(2k + 1) × (2k + 1)` texlarna kring punktens texel, där texeln `(i, j)` steg från den har vikten `(k + 1 − |i|) · (k + 1 − |j|)`: `S` är summan av vikterna för de texlar vars djup är minst punktens djup minus `shadow_reach / 1000`, delad med summan av alla vikterna, `(k + 1)^4`, och punkten flyttas `(1,4 + 1,4 · k) · shadow_r / 2048` längs normalen. Det övriga i SPEC-D.7.5 gäller som det står. Med `soft` 0 gäller SPEC-D.7.5.
- **[SPEC-I.3.5]** Skarpa bilder: med en `SHADE` vars `sharp` är `M ≥ 2` läses varje `MESH`s och `GLASS`s bild i lagret så här i stället för som SPEC-D.7.3 och SPEC-H.3.3 säger. Med `Dx` och `Dy` derivatorna av `(u, v)` med avseende på fönstrets x och y i pixelns mitt, `ρx` och `ρy` längderna av `Dx · sida` och `Dy · sida`, `ρ+` den största och `ρ−` den minsta av dem, är `K = 1` när `ρ+ = 0`, `K = M` när `ρ− = 0 < ρ+`, och annars `K = min(⌈ρ+ / ρ−⌉, M)`; bilden läses `K` gånger med `λ = log2(ρ+ / K)` som SPEC-D.7.3 och SPEC-H.3.3 säger, i punkterna `(u, v) + ((j + ½) / K − ½) · D` för `j` från 0 till `K − 1`, där `D` är `Dx` när `ρx ≥ ρy` och annars `Dy`, och färgen (och för en `GLASS` alfa) är medelvärdet av de `K` läsningarna. Med `sharp` 1 gäller SPEC-D.7.3 och SPEC-H.3.3.
- **[SPEC-I.3.6]** Relief: i en pixel av en `MESH` som inte är `olyst` och vars bild har en `RELIEF` i listan med djupet `d` ersätts normalen `n` i SPEC-D.7.4, SPEC-H.3.1 och SPEC-H.3.3 av `n' = normerad(n − d · (h_u · g_u + h_v · g_v))`, utom där punkten flyttas längs normalen för skuggan (SPEC-D.7.5, SPEC-I.3.4), som behåller `n`. Bildens höjd i en punkt är dess alfa `b / 255`, utan omräkning från sRGB. `h_u` och `h_v` läses med `λ` och storlekarna som i SPEC-D.7.3, utan `sharp`: i en storlek med sidan `w` är `h_u = (H(u + 1/w, v) − H(u − 1/w, v)) · w / 2` och `h_v = (H(u, v + 1/w) − H(u, v − 1/w)) · w / 2`, där `H` är höjden läst bilinjärt i storleken som SPEC-D.7.3 läser en storlek, och två storlekar blandas som där. `g_u` och `g_v` är hur `u` och `v` ändras längs ytan: med `Px` och `Py` derivatorna av punkten i världen och `ux`, `uy`, `vx`, `vy` derivatorna av `u` och `v`, alla med avseende på fönstrets x och y i pixelns mitt, `r1 = Py × n`, `r2 = n × Px` och `δ = Px · r1`, är `g_u = (ux · r1 + uy · r2) / δ` och `g_v = (vx · r1 + vy · r2) / δ`, och båda 0 när `δ = 0`. En normal med längden 0 förblir 0 när den normeras (SPEC-D.7.4).
- **[SPEC-I.3.7]** Solstrålar: med en `SHADE` vars `shafts` är `σ > 0`, och `l = R · sun_dir` normerad med `l.z > 0`, får pixeln `(x, y)` till sitt `P` i SPEC-H.3.3, före glöden, `exposure · σ · sun · Σ(i = 0 till 31) 0,96^i · m(Y_i) / 32`, där `Y_i = X + (Q − X) · i / 40`, `X = (x + ½, y + ½)` och `Q = (s · (cx + focal · l.x / l.z), s · (cy − focal · l.y / l.z))` är solens punkt i fönstret. `m` i en punkt är 0 när dess pixel ligger utanför fönstret eller har en yta (SPEC-I.3.1), och annars `max(0, v · l)^128`, där `v` är den normerade riktningen från ögat genom pixelns mitt, `(((x' + ½) / s − cx) / focal, (cy − (y' + ½) / s) / focal, 1)` normerad, för pixeln `(x', y')`. Med `l.z ≤ 0` får ingen pixel något.
- **[SPEC-I.3.8]** Bildens färg: en lista med en `GRADE` räknar varje pixel med `y` per kanal som SPEC-H.3.5 säger, men innan den blir sRGB blir `y_r` gånger `1 + 0,1 · warmth` och `y_b` gånger `1 − 0,1 · warmth`, och sedan varje kanal `Y + saturation · (y − Y)` med `Y = 0,2126 · y_r + 0,7152 · y_g + 0,0722 · y_b` av de värmda kanalerna, klämd till 0–1; därefter sRGB som i SPEC-H.3.5 till `s`, sedan `s = ½ + contrast · (s − ½)` och `s = s · (1 − vignette · ((x + ½ − W/2)² + (y + ½ − H/2)²) / ((W/2)² + (H/2)²))` för fönstrets bredd `W` och höjd `H` i pixlar. Sist skärps bilden: pixeln får `s + sharpen · (s − m)` per kanal, där `m` är medelvärdet av `s` i de fyra pixlarna till vänster, till höger, ovanför och nedanför, en granne utanför fönstret ersatt av den närmaste pixeln i det, klämd till 0–1 och avrundad till 8 bitar, `⌊s · 255 + ½⌋`.

## Bilaga J: ABI 1.7

Tillägg till ABI 1.6 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2 och
SPEC-I.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D, E, F, G, H och I står orörda och gäller fullt ut
i en 1.7-klient. Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`. Hotanalys:
`docs/reviews/hotanalys-brev.md`; bakgrunden står i `docs/brev/README.md`. Bilagan fryses med den första
klient som släpps med `abi_version()` 107 (SPEC-J.1.2); statusraden överst säger vilken release det är.

### J.1 Version

- **[SPEC-J.1.1]** ABI 1.7 är ABI 1.6 med tilläggen i den här bilagan: en 1.7-klient returnerar 107 från `abi_version()` och ger `abi_minor` 7 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0, 1.1, 1.2, 1.3, 1.4, 1.5 eller 1.6 är ändrad eller borttagen.
- **[SPEC-J.1.2]** ABI 1.7 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x, liksom §5, bilaga A, C, D, E, F, G, H och I inte ändras sedan ABI 1.0 till 1.6 frystes; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### J.2 Brev

En sida kan be klienten försegla och öppna brev mellan användaren och andra Vy-ID-konton. Nycklarna som gör
det finns i klientens plånbok, i den process som har fönstret, och aldrig i sidan: sidan lämnar en text och
får ett kuvert, lämnar ett kuvert och får en text och vem den är från. Kuvertet är det enda sidan skickar till
sitt relä, och ingenting i det öppnas av reläet.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 49 | `msg_device(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |
| 50 | `msg_seal(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |
| 51 | `msg_open(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.7 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 22 | `MSG_DONE` | begärans id | 0, eller en felkod | ptr | len | 1.7 |

| Id | Capability | Från |
| --- | --- | --- |
| 8 | `messaging` | 1.7 |

- **[SPEC-J.2.1]** `messaging` är en capability som är ny i 1.7: ett manifest med `abi` 1.7 eller senare får begära den som `messaging` {} (SPEC-8.2.6), och dess id i `CAPABILITY` är 8. Den beviljas aldrig utan fråga och aldrig i begränsat läge (SPEC-7.4.3), utom för en sida som SPEC-7.4.7 gäller: den frågas om som annars, frågan säger att utgivaren inte är bekräftad, och svaret gäller origin och hela nyckeln tillsammans och sparas så, som för `net`, så att en annan nyckel frågas på nytt. En sida som SPEC-7.4.8 gäller får den aldrig. Klienten frågar användaren första gången sidan anropar `msg_device`, i sin egen rad, där ingen sida ritar (SPEC-11.3.11), och frågan säger vilken sajt som frågar och vad ett ja betyder: att sajten får veta vem användaren är, som med `identity` (SPEC-G.2.1), och att klienten gör en enhet åt användaren för sajten och förseglar och öppnar brev i användarens namn när sidan ber om det, med nycklar som stannar i klienten. Frågan ställs också när ingen identitet finns i klienten, och kan då besvaras med nej eller med att användaren loggar in och sedan får frågan; ett nej sparas och gäller lika vem som än ger det. Svaret gäller origin (SPEC-9.5.1) och det konto det gavs för. När användaren tar tillbaka det eller loggar ut får varje öppen sida med origin `CAPABILITY` med `a = 8` och `b = 0`, och efter ett ja `a = 8` och `b = 1`; utan `messaging` beviljad svarar `msg_seal` och `msg_open` `E_DENIED`.
- **[SPEC-J.2.2]** `msg_device(ptr, len)` är ny i 1.7 med signaturen ovan, den fyrtionionde importen i förteckningen. Byten vid `ptr` är en åtgärd i en byte, 1 *publicera* eller 2 *bevisa*, och en fråga från sidans relä, 1–1 024 byte. Den är ett undantag från SPEC-5.3.1 som `id_sign` (SPEC-G.2.2): en sida vars manifest begär `messaging` får anropa den innan användaren har svarat, och det är anropet som får klienten att fråga. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` när manifestet inte begär `messaging`, när sidan körs i begränsat läge, eller när användaren har svarat nej för origin; `E_ARG` när `len` är under 2 eller över 1 025, åtgärden inte är 1 eller 2, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-J.2.6; `E_GESTURE` när klienten skulle behöva fråga användaren något för att svara och instansen inte har ett oanvänt tryck inom 1 s (ett tryck som i SPEC-G.2.2); annars begärans id. Svaret är `MSG_DONE` (SPEC-J.2.5). Med åtgärden 1 är dess byte enhetens publicering för reläet, och med åtgärden 2 enhetens bevis, båda bundna till origin och frågan (SPEC-J.2.9). Klienten gör enheten för origin och konto första gången den behövs. Origin är den klienten hämtade sidan från, skriven som i SPEC-G.2.4, aldrig en sidan uppger.
- **[SPEC-J.2.3]** `msg_seal(ptr, len)` är ny i 1.7 med signaturen ovan, den femtionde importen i förteckningen. Byten vid `ptr` är mottagaren och texten: en byte 1 följd av ett nyckelpaket från reläet med längden i två byte, för den enhet paketet är för, eller en byte 2 följd av en sessions id (16 byte); sedan nyttolastens art i en byte, 0 *text* eller 1 *sidans data*, och textens längd i fyra byte och texten, högst 32 768 byte. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` när `messaging` inte är beviljad; `E_ARG` när `len` är över 40 960, byten inte ligger i modulens minne eller inte har den formen, också när arten inte är 0 eller 1; `E_RATE` enligt SPEC-J.2.6; annars begärans id. Plånboken prövar själv nyckelpaketets signaturer och dess Vy-ID-certifikat (SPEC-9.5.6). Ett konto som plånboken inte har brevväxlat med för origin, och ett vars nyckel har bytts sedan, får inget kuvert förrän användaren har sagt ja i klientens egen rad (SPEC-11.3.11), och klienten frågar bara direkt efter ett tryck i sidan, som i SPEC-J.2.2. Svaret är `MSG_DONE`: med `b = 0` sessionens id (16 byte), mottagarens enhets id (16 byte) och kuvertet; med `b = E_DENIED` sade användaren nej, klienten fick inte fråga, eller också höll inte nyckelpaketet; med `b = E_NET` har kontots certifikat gått ut och plånboken har inte pinnat dess nyckel (SPEC-9.5.6); med `b = E_ARG` fanns ingen sådan session. Klienten får också svara `b = E_DENIED` i stället för att försegla text (art 0) från en förseglad origin, där det användaren skriver bara förseglas i klientens egen ruta; det är ett svar som en sida ska tåla. I en 1.7-klient är ingen origin förseglad.
- **[SPEC-J.2.4]** `msg_open(ptr, len)` är ny i 1.7 med signaturen ovan, den femtioförsta importen i förteckningen. Byten vid `ptr` är ett kuvert, högst 40 960 byte. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` när `messaging` inte är beviljad; `E_ARG` när `len` är 0 eller över gränsen, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-J.2.6; annars begärans id. Den kräver aldrig ett tryck och frågar aldrig användaren. Svaret är `MSG_DONE`: med `b = 0` sessionens id (16 byte), ett läge i en byte (0 ett konto användaren har skrivit till, med samma nyckel och enhet som då; 1 ett konto användaren inte har skrivit till, från dess första brev av vilken art som helst tills användaren skriver till det; 2 ett konto vars nyckel eller enhet är en annan än förut, tills användaren skriver till det igen), ID-tjänstens värd med längden i en byte, kontots nummer (16 byte), kontots namn med längden i en byte, avsändarens enhets id (16 byte), nyttolastens art i en byte, textens längd i fyra byte och texten; med `b = E_ARG` öppnades kuvertet inte, av vilket skäl som helst (fel form, en annan mottagare, en annan session, ändrat, sett förut, för gammalt eller från ett konto plånboken inte kan gå i god för), och sidan får inte veta vilket; med `b = E_NET` öppnades det men avsändarens certifikat har gått ut och plånboken har inte pinnat dess nyckel: ingenting i plånboken har ändrats, och samma kuvert kan öppnas senare, när ett brev med ett certifikat i sin tid har kommit från kontot (SPEC-9.5.6). Med läget 2 visar klienten bytet i sin egen yta (SPEC-9.6.1). Klienten får också svara `b = E_DENIED` i stället för att lämna text till sidan, när användaren har bestämt att text från origin bara visas förseglad; det är ett svar som en sida ska tåla.
- **[SPEC-J.2.5]** En begäran som fått ett id får exakt ett svar, `MSG_DONE` med begärans id i `a`. Med `b = 0` är `c` och `d` pekare och längd för svarets byte, lagda i modulens minne genom `vy_alloc` och giltiga tills hanteraren returnerar, som för `TEXT_INPUT`. Med `b = E_OOM` gav `vy_alloc` ingen plats: det är ett undantag från SPEC-5.1.6, som annars släpper händelsen, för att begäran ska få sitt enda svar, och svaret är förlorat för sidan. Med en felkod är `c` och `d` 0. En sida som lämnas eller laddas om får inget svar på det som väntade. Ett tal på flera byte i det en sida skickar och får enligt den här bilagan är utan tecken och little-endian.
- **[SPEC-J.2.6]** En instans har högst 16 begäranden som väntar på sitt svar, och högst 600 begäranden den senaste minuten enligt värdens klocka; en begäran utöver det får `E_RATE`. En begäran väntar tills `MSG_DONE` för den har lämnats till `vy_event`.
- **[SPEC-J.2.7]** Plånbokens nycklar finns bara i den process som har fönstret, som identitetens (SPEC-G.2.5). En klient som kör sidan i en egen process låter flikprocessen be om publiceringar, bevis, kuvert och texter men aldrig göra något av dem. Fönstrets process prövar själv det SPEC-J.2.2 till SPEC-J.2.6 säger: manifestet, användarens svar, sidans begäranden per minut, och innan den frågar användaren något att den har levererat ett tryck till sidan inom 1 s som inte redan har lett till en fråga, att fliken visas, att fönstret har fokus och att ingen annan fråga väntar. Den förseglar och öppnar bara för den origin den själv hämtade sidan från och det konto som är inloggat, och dess enheter, sessioner och svar för en origin används aldrig för en annan.
- **[SPEC-J.2.8]** Vad plånboken håller och var, vilka certifikat den godtar, och hur klienten frågar, är klientens eget mått och inte en del av ABI:t (SPEC-9.5.6, SPEC-11.3.11). Ett brevs text sparar klienten aldrig.
- **[SPEC-J.2.9]** Kuvertet, publiceringen, nyckelpaketet och beviset är byte som sidan skickar som de är och inte läser, med formatets version i den första. Formaten, och vilka versioner en klient gör och öppnar, är klientens eget mått och inte en del av ABI:t (SPEC-9.5.6). Ett brevs nyttolast har en art, förseglad med texten: den art `msg_seal` fick är den `msg_open` lämnar, och ett brev med en art som klienten inte känner öppnas inte; en 1.8-klient öppnar också en vidarebefordran, som bara en klient förseglar (SPEC-K.2.16). Kuvertet döljer sin avsändare: utan mottagarens nyckel säger det bara mottagarens enhet och ungefär hur långt det är. Plånboken räknar ett kuvert som från en avsändare bara när avsändarens certifikat håller och avsändaren har bevisat att den förseglade kuvertet.
- **[SPEC-J.2.10]** En klient utan användare, som headless-rendering och konformanssviten, svarar på importerna som den här bilagan säger med den identitet och de svar fallet anger: fallets identitet som i SPEC-G.2.8, om användaren svarar ja eller nej på frågan om `messaging` och på frågan om en ny motpart, och fallets frö. All slump plånboken använder kommer då från fröet, så att samma fall ger samma publiceringar, kuvert och svar, byte för byte. Svaret kommer före nästa händelse eller `vy_frame`, också på en begäran som sidan gör medan den tar emot ett svar. Efter ett ja på frågan om `messaging` får sidan `CAPABILITY` (SPEC-J.2.1) före svaret; efter ett nej får den `E_DENIED`, också från `msg_device` därefter, lika med och utan identitet.

## Bilaga K: ABI 1.8

Tillägg till ABI 1.7 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2,
SPEC-I.1.2 och SPEC-J.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D, E, F, G, H, I och J står
orörda och gäller fullt ut i en 1.8-klient, som också öppnar ett brev av art 2, en vidarebefordran (SPEC-J.2.9, SPEC-K.2.16). Hotanalys: `docs/reviews/hotanalys-forseglad-text.md`;
bakgrunden står i `docs/brev/bilaga-K-forslag.md`. Bilagan fryses med den första klient som släpps med
`abi_version()` 108 (SPEC-K.1.2).

### K.1 Version

- **[SPEC-K.1.1]** ABI 1.8 är ABI 1.7 med tilläggen i den här bilagan: en 1.8-klient returnerar 108 från `abi_version()` och ger `abi_minor` 8 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 till 1.7 är ändrad eller borttagen.
- **[SPEC-K.1.2]** ABI 1.8 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### K.2 Förseglad text

En förseglad sida får brev som handtag och ritar dem genom klienten. Texten bakom ett handtag, det
användaren skriver i klientens skrivruta och det användaren söker efter finns bara i klienten, i den
process som har fönstret, som plånbokens nycklar (SPEC-J.2.7).

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 52 | `msg_hold(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 53 | `msg_measure(letter: i32, w: f32, look: i32) -> i32` | `(i32, f32, i32) -> i32` | 1.8 |
| 54 | `dl_letter(letter: i32, x: f32, y: f32, w: f32, look: i32, color: i32, flags: i32) -> i32` | `(i32, f32, f32, f32, i32, i32, i32) -> i32` | 1.8 |
| 55 | `sem_letter(node_id: i32, letter: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 56 | `msg_talk(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 57 | `dl_compose(talk: i32, node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32, max: i32) -> i32` | `(i32, i32, f32, f32, f32, f32, i32, i32, i32) -> i32` | 1.8 |
| 58 | `dl_find(node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32) -> i32` | `(i32, f32, f32, f32, f32, i32, i32) -> i32` | 1.8 |
| 59 | `msg_forward(letter: i32, talk: i32) -> i32` | `(i32, i32) -> i32` | 1.8 |
| 60 | `msg_copy(letter: i32) -> i32` | `(i32) -> i32` | 1.8 |
| 61 | `msg_drop(handle: i32) -> i32` | `(i32) -> i32` | 1.8 |

| Typ | Namn | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 23 | `MSG_SIZE` | begärans id | 0, eller en felkod | höjd × 100 | bredden den mättes vid | 1.8 |
| 24 | `MSG_SENT` | samtalets handtag | 0, eller en felkod | ptr | len | 1.8 |
| 25 | `MSG_SHOW` | brevets handtag | y × 100 i brevet | 0 | 0 | 1.8 |

- **[SPEC-K.2.1]** En sida är *förseglad* när dess manifest har `abi` 1.8 eller senare och begär `messaging` med `sealed` (SPEC-8.2.7). För en förseglad sida svarar `msg_open` `E_DENIED`, som SPEC-J.2.4 låter klienten svara, och `msg_seal` förseglar sidans data (art 1) men svarar `E_DENIED` för text (art 0), som SPEC-J.2.3 låter klienten svara för en förseglad origin. Klienten minns för origin att en förseglad sida har körts där (SPEC-9.5.7) och svarar därefter likadant till varje sida från origin, också en som inte begär `sealed`, tills användaren själv tar bort det. Importerna i den här bilagan svarar `E_DENIED` till en sida som inte är förseglad, och till en förseglad när `messaging` inte är beviljad.
- **[SPEC-K.2.2]** Ett *handtag* är ett `i32` större än 0 som klienten ger instansen för ett brev eller ett samtal. Handtag, längder och andra tal på flera byte i den här bilagan är little-endian (SPEC-J.2.5). Handtagen numreras 1, 2, 3 och så vidare i den ordning klienten lägger de svar som bär dem, för brev och samtal tillsammans, och ett nummer används aldrig två gånger i instansen. Ett handtag gäller bara den instans som fick det och upphör när sidan lämnas eller laddas om och vid `msg_drop`. Ingenting om texten går att läsa ur numret, och två handtag för samma text är olika. En instans håller högst 4 096 brev, 64 samtal och 16 MiB text; ett svar som skulle ge fler får `b = E_QUOTA`, och brevet är då inte öppnat.
- **[SPEC-K.2.3]** `msg_hold(ptr, len)` är den femtioandra importen. Byten vid `ptr` är ett kuvert, som i SPEC-J.2.4. Den prövar i den här ordningen och returnerar det första som gäller: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `len` är 0 eller över 40 960, eller byten inte ligger i modulens minne; `E_RATE` enligt SPEC-K.2.14; annars begärans id. Den kräver aldrig ett tryck. Svaret är `MSG_DONE` (SPEC-J.2.5): med `b = 0` byten som SPEC-J.2.4 säger till och med avsändarens enhets id, och sedan nyttolastens art i en byte; med art 0 brevets handtag i fyra byte och ingenting av texten, med art 1 datans längd i fyra byte och datan. Med `b = E_ARG`, `b = E_NET` och `b = E_QUOTA` som i SPEC-J.2.4 och SPEC-K.2.2.
- **[SPEC-K.2.4]** `msg_measure(letter, w, look)` är den femtiotredje importen. Klienten lägger ut brevets text som `dl_text` skulle (SPEC-6.4.3), i den fasta stilen `look` vid bredden `b = ⌊w / 64⌋ · 64` logiska pixlar, och svarar med höjden. En *fast stil* är en av fyra: rollen `ui` (SPEC-6.4.2), med `emoji` för de tecken den saknar, vikten 400 och storleken 14, 16, 20 eller 24 logiska pixlar för `look` 0, 1, 2 och 3. Inget typsnitt, ingen storlek och ingen vikt som sidan har valt påverkar hur en förseglad text läggs ut. Den prövar i den här ordningen: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag i instansen, `w` inte är ett ändligt tal mellan 192 och 16 384, eller `look` inte är 0–3; `E_QUOTA` när brevet redan är mätt med fyra andra par av `b` och `look`; `E_RATE` enligt SPEC-K.2.14; annars begärans id. Svaret är `MSG_SIZE` med begärans id i `a`, `b = 0`, höjden × 100 avrundad uppåt i `c` och `b` i `d`. Ett par som redan är mätt besvaras igen och räknas inte en gång till.
- **[SPEC-K.2.5]** `dl_letter(letter, x, y, w, look, color, flags)` är den femtiofjärde importen. Den lägger en `LETTER` (SPEC-K.3.1) i den öppna listan: brevet med övre vänstra hörnet i `(x, y)`, utlagt vid bredden `⌊w / 64⌋ · 64` i den fasta stilen `look` och i färgen `color` (RGBA som i `text_style`, SPEC-5.2.5), så högt som det mättes. Den prövar i den här ordningen: `E_DL_STATE` utan öppen lista; `E_DL_FULL` när listan inte har plats (SPEC-6.1.6); `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag i instansen, när paret av bredd och `look` inte har mätts med ett svar som har lämnats till instansen, när `x` eller `y` inte är ändliga, eller när `flags` har en annan bit än 0 satt; annars 0. Bit 0 låter användaren markera i brevet (SPEC-K.4.3). Ett anrop som ger ett fel lägger ingenting i listan.
- **[SPEC-K.2.6]** `sem_letter(node_id, letter)` är den femtiofemte importen. Den ger noden `node_id`, som sidan har registrerat med `sem_node` i samma frame, brevets text i det träd klienten lämnar till systemet (SPEC-K.5.1), i stället för den text sidan gav noden. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när ingen sådan nod finns i framen, nodens roll inte är `text`, `listitem` eller `cell`, eller `letter` inte är ett brevs handtag; annars 0.
- **[SPEC-K.2.7]** `msg_talk(ptr, len)` är den femtiosjätte importen. Byten vid `ptr` är en mottagare som i `msg_seal` (SPEC-J.2.3). Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `len` är över 40 960, byten inte ligger i modulens minne eller inte har formen; `E_RATE`; annars begärans id. Klienten prövar mottagaren som för `msg_seal`: ett konto användaren inte har skrivit till, eller vars nyckel eller enhet har bytts, får ett samtal först när användaren har sagt ja i klientens rad efter ett tryck i sidan. Svaret är `MSG_DONE`: med `b = 0` samtalets handtag i fyra byte och mottagarens enhets id (16 byte); med `b = E_DENIED` sade användaren nej; `E_NET` och `E_ARG` som i SPEC-J.2.3; `E_QUOTA` enligt SPEC-K.2.2.
- **[SPEC-K.2.8]** `dl_compose(talk, node_id, x, y, w, h, look, color, max)` är den femtiosjunde importen. Den lägger en `COMPOSE` (SPEC-K.3.2) i den öppna listan: klientens skrivruta för samtalet i rutan `(x, y, w, h)`, i den fasta stilen och färgen, bunden till noden `node_id` och för högst `max` byte text. Den prövar: `E_DL_STATE`; `E_DL_FULL`; `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `talk` inte är ett samtals handtag, noden inte är en `textbox` som registrerats i framen, `w` eller `h` inte är ändliga tal på minst 16, `max` inte ligger mellan 1 och 32 768, `look` inte är 0–3, eller listan redan har en `COMPOSE`; annars 0. Det användaren skriver i rutan är klientens (SPEC-K.4.1) och står kvar med samtalet medan instansen lever, men aldrig på disk. När användaren trycker Enter i rutan med text i den förseglar klienten texten som art 0 till samtalets mottagare, tömmer rutan och ger sidan `MSG_SENT` med samtalet i `a`: med `b = 0` och byten vid `c` och `d` sessionens id (16 byte), ett handtag för det skickade brevet (fyra byte), mottagarens enhets id (16 byte), kuvertets längd i två byte och kuvertet; med `b = E_NET` har kontots certifikat gått ut (SPEC-J.2.3), och texten står kvar i rutan.
- **[SPEC-K.2.9]** `dl_find(node_id, x, y, w, h, look, color)` är den femtioåttonde importen. Den lägger en `FIND` (SPEC-K.3.3): klientens sökruta, bunden till noden `node_id`. Den prövar som `dl_compose` utom för samtalet och `max`, och `E_ARG` när listan redan har en `FIND`. Det användaren söker efter är klientens: klienten letar efter det i texterna bakom instansens brev, markerar träffarna där den ritar dem (SPEC-K.3.1), och när användaren går till en träff med Enter (nästa) eller Skift+Enter (förra) ger den sidan `MSG_SHOW` med brevets handtag i `a` och träffens y i brevet × 100, vid den bredd brevet senast ritades, i `b`. Ingenting annat om sökningen eller träffarna går till sidan.
- **[SPEC-K.2.10]** `msg_forward(letter, talk)` är den femtionionde importen. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag eller `talk` inte ett samtals; `E_RATE`; `E_GESTURE` när instansen inte har ett oanvänt tryck inom 1 s (som i SPEC-J.2.2); annars begärans id. Klienten frågar användaren i sin egen rad varje gång, med det konto brevet först var från och det konto det skulle gå till, vart och ett med namn och ID-tjänst (SPEC-11.3.13), och förseglar efter ett ja brevet till samtalets mottagare som SPEC-K.2.16 säger. Svaret är `MSG_DONE`: med `b = 0` byten som i `MSG_SENT` (SPEC-K.2.8); med `b = E_DENIED` sade användaren nej, eller också har användaren sagt nej tre gånger i instansen, och då svarar klienten så utan att fråga tills sidan laddas om.
- **[SPEC-K.2.11]** `msg_copy(letter)` är den sextionde importen. Den prövar: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när `letter` inte är ett brevs handtag; `E_GESTURE` när instansen inte har ett oanvänt tryck inom 1 s (som i SPEC-J.2.2); annars 0, och trycket är använt. Klienten frågar användaren i sin egen rad varje gång, med sajtens namn, om brevets text får läggas i systemets urklipp, där andra program kan läsa den, och lägger den där först efter ett ja. De senaste 4 096 texterna som klienten har lagt i urklippet ur brev sedan den startade ger den inte till någon sida, varken när användaren klistrar in (SPEC-8.2.4) eller som urklippet (SPEC-5.2.12); en text som urklippet håller från en tidigare körning behöver klienten inte känna igen. Sidan får inget svar på anropet och aldrig brevets text. Av frågan kan den högst sluta sig till att klienten frågade och vad användaren svarade: musens lås släpps när frågan kommer och ges inte medan den visas (SPEC-11.3.8, SPEC-E.2.2, SPEC-E.2.4), så sidan kan se när frågan stängdes, och efter ett ja ger användarens inklistring i sidan ingen `TEXT_INPUT`, bara de tangenter som en inklistring annars också ger sidan, som `KEY_UP` för V.
- **[SPEC-K.2.12]** `msg_drop(handle)` är den sextioförsta importen. Den släpper ett brevs eller ett samtals handtag: `E_DENIED` enligt SPEC-K.2.1; `E_ARG` när det inte är ett handtag i instansen; annars 0. Klienten glömmer texten eller utkastet, och numret används inte igen.
- **[SPEC-K.2.13]** Texten bakom ett handtag, det användaren skriver i en `COMPOSE` och det användaren söker efter i en `FIND` finns bara i den process som har fönstret. En klient som kör sidan i en egen process ger flikprocessen handtag, höjder och kuvert, aldrig text. Fönstrets process prövar själv det SPEC-K.2.1 till SPEC-K.2.12 säger, räknar måtten, tar tangenterna (SPEC-K.4.1), frågar i sin rad och ritar `LETTER`, `COMPOSE` och `FIND` ur sitt eget förråd. I en klient utan egen flikprocess finns ingen byte av texten någonsin i modulens minne.
- **[SPEC-K.2.14]** Begärandena enligt den här bilagan räknas med i gränserna i SPEC-J.2.6, för bilaga J och K tillsammans. `MSG_SIZE` och ett `MSG_DONE` för `msg_hold` lämnas tidigast före sidans nästa `vy_frame` efter begäran.
- **[SPEC-K.2.15]** En klient utan användare (SPEC-J.2.10) svarar på importerna i den här bilagan med fallets identitet, svar och frö, och lägger ut texter med referensens textformning (SPEC-11.3.2), så att samma fall ger samma handtag, höjder och kuvert. Fallets `text_input` och `key_down` medan en ruta har tangenterna (SPEC-K.4.1) går till klientens ruta, som i ett fönster. Frågan om en kopia (SPEC-K.2.11) har inget svar i ett fall: klienten lägger brevets text i sitt urklipp utan att fråga.
- **[SPEC-K.2.16]** En vidarebefordran (SPEC-K.2.10) av ett brev från ett annat konto förseglas som en art för sig, som bara klienten förseglar och aldrig `msg_seal`, med namnet på det konto brevet först var från, dess ID-tjänsts värd och texten (SPEC-J.2.9). Det första kontot är avsändarens uppgift och inget som någon har gått i god för: klienten prövar bara att det har den form ett Vy-ID-certifikat ger ett konto, ett namn av 3 till 20 tecken av `a`–`z`, `0`–`9` och `_` som börjar med en bokstav och en värd av led av `a`–`z`, `0`–`9` och `-`, högst med en port. En vidarebefordran utan den formen öppnas inte och ändrar ingenting, som ett brev av en okänd art (SPEC-J.2.9): en giltig klient gör det aldrig, och att visa det som avsändarens eget brev vore att visa den vidarebefordrade texten som avsändarens ord. Ett vidarebefordrat brev som vidarebefordras igen behåller det första kontot, och frågan före det nämner också det konto som skickade det (SPEC-11.3.13); ett brev som användaren själv har skrivit vidarebefordras som text, art 0. En 1.8-klient lämnar den till sidan som text: en förseglad sida får art 0 och ett handtag, och klienten lägger raden "Vidarebefordrat från {namn}@{tjänst}" först i brevets text, där den mäts och ritas med texten; en sida som läser breven (bilaga J) får art 0 och texten med samma rad först. Mottagaren ser alltså aldrig ett vidarebefordrat brev som avsändarens eget.

### K.3 Opkoder

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x12 | `LETTER` | x, y, w, h: f32; letter: u32; look: u8; color: u32; flags: u8 | 27 | 1.8 |
| 0x13 | `COMPOSE` | x, y, w, h: f32; talk: u32; node: u32; look: u8; color: u32; max: u32 | 34 | 1.8 |
| 0x14 | `FIND` | x, y, w, h: f32; node: u32; look: u8; color: u32 | 26 | 1.8 |

- **[SPEC-K.3.1]** `LETTER` skapas bara av `dl_letter`, med den avrundade bredden i `w` och den mätta höjden i `h`. Den som ritar tar texten ur sitt eget förråd, lägger ut den vid `w` i den fasta stilen och ritar den i färgen, med övre vänstra hörnet i `(x, y)`, och klipper den till rutan. Under texten ritar den sökträffarna (SPEC-K.2.9); användarens markering ritar klienten över allt som sidan har ritat (SPEC-K.4.3). Den litar inte på listan: en `LETTER` vars handtag inte är instansens, vars par av bredd och `look` inte är mätt, vars `look` inte är 0–3 eller vars `h` inte är den höjd den själv mätte, ritar ingenting.
- **[SPEC-K.3.2]** `COMPOSE` ritar klientens skrivruta: utkastet i den fasta stilen och färgen, radbrutet vid `w`, rullat så att markören syns och klippt till rutan, med markör och markering. Klienten ritar om rutan när utkastet, markören eller markeringen ändras, utifrån den senaste listan och utan att anropa sidan: ingen `vy_frame` och ingen händelse följer av att användaren skriver. Omritningen görs bara i de bilder fönstret ändå visar, så att sidans `vy_frame` anropas vid samma tider och med samma `dt_ms` och `now_ms` som om ingen skrev.
- **[SPEC-K.3.3]** `FIND` ritar klientens sökruta på samma sätt, med frågan och antalet träffar.
- **[SPEC-K.3.4]** I rasteriseringens budget (SPEC-5.3.3) kostar en `LETTER`, en `COMPOSE` och en `FIND` som en `RECT` med samma ruta, vad texten än är (SPEC-9.3.7). Klienten lägger ut ett brevs text när paret mäts, utanför sidans frame, och ritar sedan en `LETTER` ur det: i en bild tar den tiden för sin ruta, inte för sin text.

### K.4 Tangenter, pekare och markering

- **[SPEC-K.4.1]** Från det att fokus (SPEC-10.3.1) ligger på en nod som är bunden till en `COMPOSE` eller en `FIND` i den senaste listan har den rutan tangenterna, tills användaren flyttar fokus med Tab, Skift+Tab eller ett tryck utanför rutan, eller sidan lämnas. Vad sidan gör med rutan och noden under tiden ger den inga tangenter, och en av klientens rutor har dem hela tiden: slutar listan binda rutan, eller försvinner noden, har rutan som den senast var bunden tangenterna ändå, och binder listan noden till en annan `COMPOSE` eller en `FIND`, för ett annat samtal eller för sökningen, har den rutan tangenterna från den listan. Medan en ruta har tangenterna tar klienten `KEY_DOWN`, `KEY_UP`, `TEXT_INPUT` och `IME_COMPOSE`, och sidan får ingen av dem, utom `KEY_DOWN` och `KEY_UP` för Escape (41); det användaren skriver hamnar i samtalets utkast eller i sökningen, aldrig hos sidan. Tab och Skift+Tab flyttar fokus som förut, och sidan får `FOCUS` för noden. Pekarhändelser inom rutan går till klienten och inte till sidan, utom det `POINTER_DOWN` som flyttar fokus dit. Att klistra in i rutan är klientens. En klient med egen flikprocess släpper rutan när fönstrets process själv har gett sidan användarens Tab eller tryck, vad flikprocessen än säger om fokus (SPEC-K.2.13). Lämnas sidan medan en ruta har tangenterna, av sidan själv (SPEC-5.2.10) eller av användaren, får nästa sida i fliken ingen tangent utom Tab och ingen text förrän användaren har tryckt i den eller tryckt Tab där: det användaren fortsätter att skriva hamnar inte hos den.
- **[SPEC-K.4.2]** Fokusmarkeringen kring rutan ritar sidan, som annan fokusmarkering (SPEC-10.3.3).
- **[SPEC-K.4.3]** I en `LETTER` med flaggan för markering och en färg vars alfa är minst 128 markerar användaren text genom att dra med den primära knappen, inom den del av brevet som sidans klipp låter synas: både trycket och dragets slut hålls där. Klienten ritar markeringen över allt som sidan har ritat. Efter ett tryck i ett sådant brev, tills användaren trycker någon annanstans eller trycker Escape eller sidan slutar rita brevet, är Ctrl+C (Cmd+C på en Mac) klientens, vad markeringen än innehåller: klienten lägger den markerade texten, om någon, i systemets urklipp, och sidan får varken trycket eller släppet av C. Ctrl+X är sidans som förut. Finns både en markering av sidans text (SPEC-10.2.2) och en i ett brev, kopierar Ctrl+C den som gjordes sist. Sidan får pekarhändelserna som förut, men aldrig vad som är markerat.

### K.5 Tillgänglighet

- **[SPEC-K.5.1]** Det träd klienten lämnar till systemet (SPEC-10.2.1) har brevets text i en nod som `sem_letter` har bundit, utkastet i noden för en `COMPOSE` och frågan i noden för en `FIND`, och markerar dem som förseglade. Det träd sidan har registrerat har ingen av texterna. `vy-cli --dump-semantic` (SPEC-10.2.3) skriver det träd klienten lämnar, med texten och `"sealed": true` i de noderna.

## Bilaga L: ABI 1.9

Tillägg till ABI 1.8 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2,
SPEC-I.1.2, SPEC-J.1.2 och SPEC-K.1.2: nya nummer, inga ändrade. §5, bilaga A, C, D, E, F, G, H, I, J och K
står orörda och gäller fullt ut i en 1.9-klient. Bilagan gäller ABI:ts minor-version, den som står i
manifestets `abi`. Hotanalys: `docs/reviews/hotanalys-hud-och-leder.md` för L.2 och L.3 och
`docs/reviews/hotanalys-gnistor-och-band.md` för L.4 och L.5, `docs/reviews/hotanalys-ritstil.md` för
L.6 och L.7, `docs/reviews/hotanalys-skarpedjup.md` för L.8 och L.9 och
`docs/reviews/hotanalys-kantljus.md` för L.10 och L.11, `docs/reviews/hotanalys-luft.md` för L.12 och
L.13, `docs/reviews/hotanalys-vatten.md` för L.14 och L.15 och `docs/reviews/hotanalys-manga.md` för
L.16 och L.17, `docs/reviews/hotanalys-material.md` för L.18 och L.19 och
`docs/reviews/hotanalys-urklipp.md` för L.20 och L.21, `docs/reviews/hotanalys-spegling.md`
för L.22 och L.23, `docs/reviews/hotanalys-skugga-langt-bort.md` för L.24 och L.25,
`docs/reviews/hotanalys-genomsken.md` för L.26 och L.27, `docs/reviews/hotanalys-vind.md` för
L.28 och L.29, `docs/reviews/hotanalys-molnskugga.md` för L.30 och L.31,
`docs/reviews/hotanalys-paketets-filer.md` för L.32, `docs/reviews/hotanalys-handkontroll.md`
för L.33 och `docs/reviews/hotanalys-malade-bilder.md` för L.34 och L.35; bakgrunden står i
`docs/3d-lager/studio/README.md`. Bilagan fryses med den första klient som släpps med `abi_version()` 109
(SPEC-L.1.2); statusraden överst säger vilken release det är.

### L.1 Version

- **[SPEC-L.1.1]** ABI 1.9 är ABI 1.8 med tilläggen i den här bilagan: en 1.9-klient returnerar 109 från `abi_version()` och ger `abi_minor` 9 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 till 1.8 är ändrad eller borttagen.
- **[SPEC-L.1.2]** ABI 1.9 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### L.2 Hud och leder

3D-lagret får modeller med hud: varje hörn följer upp till fyra leder med vikter, och sidan ger
ledernas matriser i varje bild, så att en figur böjer armar, ben och kläder i stället för att vara
stela delar. Skelettet, animationen och blandningen mellan två rörelser räknas i sidan; klienten
böjer hörnen. Ingen av dem kräver en capability, och inget i bilaga D, H eller I ändras: en lista
utan dem ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 62 | `m3_skin(ptr: i32, len: i32) -> i32` | `(i32, i32) -> i32` | 1.9 |
| 63 | `dl_bend(model: i32, ptr: i32, joints: i32) -> i32` | `(i32, i32, i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x15 | `BEND` | model: u32; m[12]: f32; image: u16; tint[3], gloss: f32; flags: u8; joints: u16; joint[joints][12]: f32 | 74 + 48 · joints | 1.9 |

- **[SPEC-L.2.1]** `m3_skin(ptr, len)` är ny i 1.9 med signaturen ovan, den sextioandra importen i förteckningen, och läser `len` byte vid `ptr`, little-endian: `n: u32`, `k: u32`, `j: u32`, `n` hörn om 44 byte (`x, y, z, nx, ny, nz, u, v: f32; r, g, b, 0: u8; a0, a1, a2, a3: u8; b0, b1, b2, b3: u8`) och `k` index (`u16`). Ett hörns 36 första byte är ett hörn som i SPEC-D.5.1, `a0`–`a3` dess leder och `b0`–`b3` deras vikter. Den prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `len` är under 12 eller över 12 + 44 · 65 536 + 2 · 3 000 000 (utan kopia), eller när byten inte ligger i modulens minne; `E_ARG` när `n`, `k`, ett index, ett läge, en normal, en bildkoordinat eller ett hörns fjärde färgbyte bryter mot det SPEC-D.5.1 kräver av en modell, när `len` inte är `12 + 44·n + 2·k`, när `j` inte är 1–256, när en led i ett hörn är `j` eller större, eller när ett hörns fyra vikter inte summerar till 255; `E_QUOTA` enligt SPEC-D.4.4, där modellen räknas med sitt `len`, eller när instansen redan har fått id 2^31 − 1. Annars blir modellen levande och `m3_skin` returnerar dess id, ur samma följd som `m3_model` (SPEC-D.5.1). Den kräver ingen capability och gäller med eller utan öppen lista. Modellen har hud med `j` leder; `m3_drop` släpper den som en annan modell (SPEC-D.5.2), och en `MESH` eller `GLASS` ritar den med hörnens lägen och normaler som de står, utan att böja den.
- **[SPEC-L.2.2]** `dl_bend(model, ptr, joints)` är ny i 1.9 med signaturen ovan, den sextiotredje importen i förteckningen, och läser `72 + 48 · joints` byte vid `ptr`: de 72 byte som `dl_mesh` läser (SPEC-D.5.4), och sedan `joints` ledmatriser `J[12]: f32`, rad för rad (3 × 4, från modellens hörn som de står till där leden har dem). Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-L.2.3; `E_ARG` när `joints` inte är 1–256; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2), enligt SPEC-D.4.3 och SPEC-L.2.3, när listan redan har 1 024 `BEND`, eller när dess `BEND` med den här skulle ha mer än 65 536 leder; `E_ARG` när byten inte ligger i modulens minne, när `model` inte är en levande modells id, när modellen saknar hud eller när `joints` inte är modellens antal leder; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när ett tal i matrisen eller i en ledmatris inte är ändligt med belopp högst 2^20, när en kanal i `tint` inte ligger i 0–2 eller `gloss` inte i 0–1, eller när `flags` har en annan bit än 0, 1 och 2 satt. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.2.3]** I en lista hör `BEND` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND` och `CLOUDS`, i vilken ordning som helst med dess `MANY`, och före dess `GLASS`: `dl_bend` ger `E_DL_STATE` när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND`, `CLOUDS`, `BEND` eller `MANY`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade` eller `dl_relief` efter en `BEND` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1 och SPEC-I.2.1 säger, och en `dl_toon` som SPEC-L.6.1, en `dl_focus` som SPEC-L.8.1, en `dl_rim` som SPEC-L.10.1, en `dl_air` som SPEC-L.12.1, en `dl_matter` som SPEC-L.18.1, en `dl_cut` som SPEC-L.20.1, en `dl_mirror` som SPEC-L.22.1, en `dl_far` som SPEC-L.24.1, en `dl_sheer` som SPEC-L.26.1, en `dl_wind` som SPEC-L.28.1 och en `dl_clouds` som SPEC-L.30.1 säger, och en `dl_glass` lägger sin `GLASS` efter den. En lista har högst 1 024 `BEND` med sammanlagt högst 65 536 leder, och gränserna i SPEC-D.4.3 räknar varje `BEND` som en `MESH`: högst 4 096 `MESH`, `BEND` och `GLASS` tillsammans, och deras modellers trianglar och hörn tillsammans.
- **[SPEC-L.2.4]** `BEND` är opkod 0x15 med fälten ovan i den ordningen, little-endian, `74 + 48 · joints` byte med opkoden, och skapas bara av `dl_bend`: modellens id, matrisen, bildens resurs (0: ingen), färgtonen, glansen och flaggorna som i en `MESH` (SPEC-D.6.2), antalet leder och ledmatriserna, med värdena som `dl_bend` prövade dem. `flags` bit 0 är `olyst`, bit 1 `kastar skugga` och bit 2 `tar emot skugga`.
- **[SPEC-L.2.5]** Den som ritar litar inte på listan: inget lager ritas när listans `BEND` inte står som SPEC-L.2.3 säger, är fler än den tillåter eller har fler leder, eller när en `BEND` har ett antal leder som inte är 1–256; och en `BEND` ritas inte när dess modell inte finns hos den som ritar eller saknar hud, när `joints` inte är modellens antal leder, när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när ett värde bryter mot SPEC-L.2.2. Listans övriga opkoder ritas ändå.
- **[SPEC-L.2.6]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `BEND` efter dess `MESH` och före dess `GLASS`, i listans ordning. En `BEND` som inte ryms ritas inte, och inte heller någon `BEND` eller `GLASS` efter den eller någon av listans övriga opkoder, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3), som för en `MESH`.

### L.3 Hur en modell böjs

Reglerna lägger till D.7, H.3 och I.3 och gäller som dem (SPEC-D.7.7): de är skrivna i reella tal, och
hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.3.1]** En `BEND` ritas som den `MESH` den vore med samma modell, matris, bild, färgton, glans och flaggor, efter listans `MESH` och i listans ordning, i allt som D.7, H.3 och I.3 säger om en `MESH`, också i skuggkartan, förpasset och reliefen, med två skillnader: vilken sida som ljussätts (SPEC-L.3.2) och att modellens hörn är böjda. Hörnet med läget `p`, normalen `n`, lederna `a0`–`a3` och vikterna `b0`–`b3` (SPEC-L.2.1) har matrisen `B = Σ (b_i / 255) · J_{a_i}`, summan för `i` från 0 till 3 av ledmatriserna (SPEC-L.2.2) som 3 × 4-matriser, och ritas med läget `B · (p, 1)` och normalen `n` gånger kofaktormatrisen av `B`:s övre 3 × 3, med omvänt tecken när dess determinant är negativ, som SPEC-D.7.4 gör med en `MESH`s matris, och sedan delad med sin längd: en normal med längden 0 förblir 0 (SPEC-D.7.4). Hörnets bildkoordinat och färg är som de står.
- **[SPEC-L.3.2]** En `BEND` ljussätts på den sida som ögat ser: där normalen `n` i SPEC-D.7.4, före reliefen (SPEC-I.3.6), pekar från ögat, `n·v < 0`, används `n − 2 · (n·v) · v` i dess ställe, också för skuggans förflyttning (SPEC-D.7.5) och i spegelbilden (SPEC-L.23.1). Insidan av ett tyg som kommer fram när figuren böjs får så ljuset som sin omgivning, och inte det som faller på dess andra sida. En `MESH` och en instans av en `MANY` ljussätts som SPEC-D.7.4 säger.

### L.4 Gnistor och band

3D-lagret får gnistor och band: många små kvadrater vända mot ögat, för eld, gnistor, damm och
magi, och band genom en rad punkter, för spåret efter ett svärd eller en besvärjelse. Sidan räknar
varje gnistas och punkts läge, storlek, färg och vridning i varje bild, med sina egna slumptal ur
ett frö om den vill ha slump (SPEC §2, princip 5); klienten gör kvadraterna och banden av listan
och ritar dem som glas, utan slump, klocka eller tillstånd mellan bilderna. Ingen av dem kräver en
capability, och inget i bilaga D, H, I eller L.2 och L.3 ändras: en lista utan dem ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 64 | `dl_sparks(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 1.9 |
| 65 | `dl_trail(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x16 | `SPARKS` | image: u16; tint[3]: f32; cells, flags: u8; count: u16; spark[count]: x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16 | 19 + 24 · count | 1.9 |
| 0x17 | `TRAIL` | image: u16; tint[3]: f32; flags: u8; count: u16; point[count]: x, y, z, width: f32; r, g, b, a: u8 | 18 + 20 · count | 1.9 |

- **[SPEC-L.4.1]** `dl_sparks(ptr, count)` är ny i 1.9 med signaturen ovan, den sextiofjärde importen i förteckningen, och läser `24 + 24 · count` byte vid `ptr`, little-endian: `image: i32`, `tint[3]: f32`, `cells: i32`, `flags: i32` och sedan `count` gnistor om 24 byte (`x, y, z, size: f32; r, g, b, a, cell, 0: u8; turn: u16`). Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-L.4.3; `E_ARG` när `count` inte är 1–16 384; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2), enligt SPEC-D.4.3 och SPEC-L.4.3, eller när listans gnistor med de här skulle vara fler än 65 536; `E_ARG` när byten inte ligger i modulens minne; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när en kanal i `tint` inte ligger i 0–64, när `cells` inte är 1–16, när `flags` har en annan bit än 1 satt, när ett läge eller en storlek inte är ett ändligt tal med belopp högst 2^20, när en storlek är negativ, när en gnistas `cell` inte är mindre än `cells · cells` eller när dess sjätte byte inte är 0. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.4.2]** `dl_trail(ptr, count)` är ny i 1.9 med signaturen ovan, den sextiofemte importen i förteckningen, och läser `20 + 20 · count` byte vid `ptr`, little-endian: `image: i32`, `tint[3]: f32`, `flags: i32` och sedan `count` punkter om 20 byte (`x, y, z, width: f32; r, g, b, a: u8`). Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista eller enligt SPEC-L.4.3; `E_ARG` när `count` inte är 2–256; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller enligt SPEC-D.4.3 och SPEC-L.4.3; `E_ARG` när byten inte ligger i modulens minne; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när en kanal i `tint` inte ligger i 0–64, när `flags` har en annan bit än 1 satt, när ett läge eller en bredd inte är ett ändligt tal med belopp högst 2^20 eller när en bredd är negativ. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.4.3]** I en lista hör `SPARKS` och `TRAIL` till 3D-delen (SPEC-D.4.2) och står där en `GLASS` får stå: efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF` och `BEND`, i vilken ordning som helst med dess `GLASS` och med varandra. `dl_sparks` och `dl_trail` ger `E_DL_STATE` när listan inte har en `SCENE` eller när dess senaste opkod inte hör till 3D-delen, som `dl_glass` (SPEC-H.2.1); en `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief` eller `dl_bend` efter en `SPARKS` eller `TRAIL` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1 och SPEC-L.2.3 säger. En lista har sammanlagt högst 65 536 gnistor i sina `SPARKS`, och gränserna i SPEC-D.4.3 räknar varje `SPARKS` och `TRAIL` som en `MESH` vars modell har de trianglar och hörn som SPEC-L.5.1 och SPEC-L.5.2 gör: två trianglar och fyra hörn för varje gnista, och `2 · (count − 1)` trianglar och `2 · count` hörn för ett band.
- **[SPEC-L.4.4]** `SPARKS` och `TRAIL` är opkoderna 0x16 och 0x17 med fälten ovan i den ordningen, little-endian, `19 + 24 · count` respektive `18 + 20 · count` byte med opkoden, och skapas bara av `dl_sparks` och `dl_trail`, med värdena som de prövade dem. `flags` bit 1 är `adderande`, som i en `GLASS` (SPEC-H.2.5).
- **[SPEC-L.4.5]** Den som ritar litar inte på listan: inget lager ritas när listans `SPARKS` och `TRAIL` inte står som SPEC-L.4.3 säger, när dess gnistor är fler än den tillåter, eller när en `SPARKS` har ett `count` som inte är 1–16 384 eller en `TRAIL` ett som inte är 2–256; och en `SPARKS` eller `TRAIL` ritas inte när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när ett värde bryter mot SPEC-L.4.1 eller SPEC-L.4.2. Listans övriga opkoder ritas ändå.
- **[SPEC-L.4.6]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `SPARKS` och `TRAIL` med dess `GLASS`, efter dess `MESH` och `BEND`, i listans ordning. En `SPARKS` eller `TRAIL` som inte ryms ritas inte, och inte heller någon `GLASS`, `SPARKS` eller `TRAIL` efter den eller någon av listans övriga opkoder, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3), som för en `GLASS`.

### L.5 Hur gnistor och band ritas

Reglerna lägger till D.7, H.3, I.3 och L.3 och gäller som dem (SPEC-D.7.7): de är skrivna i reella tal,
och hur nära dem en implementation ska ligga står i SPEC-11.3.3. Med `view` som `[R | t]`
(SPEC-D.7.4) är `R0` och `R1` `R`:s första och andra rad och `o = −Rᵀ·t` ögat i världen.

- **[SPEC-L.5.1]** En `SPARKS` gör av varje gnista, i opkodens ordning, en kvadrat vänd mot ögat. Med `n = cells`, `p = (x, y, z)`, `s = size / 2`, `θ = 2π · turn / 65 536` och för hörnen `k` = 0, 1, 2 och 3 talen `(dx, dy)` = (−1, −1), (1, −1), (1, 1) och (−1, 1) har hörn `k` läget `p + s · ((dx · cos θ − dy · sin θ) · R0 + (dx · sin θ + dy · cos θ) · R1)`, bildkoordinaten `((cell mod n + (1 + dx) / 2) / n, (⌊cell / n⌋ + (1 − dy) / 2) / n)`, färgen `(r, g, b)` och alfa `a / 255`, och gnistans trianglar är hörnen (0, 1, 2) och (0, 2, 3) i den ordningen. När `view` vrider utan att skala är `R0` och `R1` ögats höger och upp i världen, och kvadraten har sidan `size` och är vriden `θ` moturs som ögat ser den.
- **[SPEC-L.5.2]** En `TRAIL` med punkterna `p_0` till `p_{m−1}` (`m = count`) gör ett band vänt mot ögat. Med `d_i = p_{i+1} − p_{i−1}`, där `p_{−1}` är `p_0` och `p_m` är `p_{m−1}`, och `e_i` vektorprodukten `d_i × (o − p_i)` normerad (en vektor med längden 0 förblir 0, som i SPEC-D.7.4), har punkt `i` två hörn: `A_i = p_i + (width_i / 2) · e_i` med bildkoordinaten `(i / (m − 1), 0)` och `B_i = p_i − (width_i / 2) · e_i` med bildkoordinaten `(i / (m − 1), 1)`, båda med punktens färg `(r, g, b)` och alfa `a / 255`. Bandets trianglar är, för `i` från 0 till `m − 2` och i den ordningen, `(A_i, B_i, B_{i+1})` och `(A_i, B_{i+1}, A_{i+1})`.
- **[SPEC-L.5.3]** En `SPARKS` eller `TRAIL` ritas bland listans `GLASS`, i listans ordning, som den `GLASS` (SPEC-H.3.2) den vore med en modell av de hörn och trianglar som SPEC-L.5.1 eller SPEC-L.5.2 gör, i världen (matrisen är identiteten), opkodens `image` och `tint`, `gloss` 0, `olyst`, utan att ta emot skugga och `adderande` när dess `flags` säger det, med en skillnad: i stället för `opacity · α` är `a` i SPEC-H.3.2 hörnens alfa, interpolerad perspektivriktigt som deras färg, gånger `α`. Som en `GLASS` ritas de inte i skuggkartan.

### L.6 Ritstil

3D-lagret kan ritas tecknat, som rutor ur en handritad film: solens och lampornas ljus faller i
några få toner i stället för en jämn övergång, skuggsidan får en egen färg, ljuset från himlen
jämnas ut över en kropp, och tuschlinjer dras där en form slutar mot något bakom den och där en yta
viker sig. Linjerna ritas ur förpasset i SPEC-I.3.1, som har djupet och normalen i varje pixel.
`TOON` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.5 ändras utom att `BEND` får
stå efter en `TOON` (SPEC-L.2.3): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 66 | `dl_toon(ptr: i32) -> i32` | `(i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x18 | `TOON` | bands: u8; soft: f32; shadow[3]: f32; flat, ink: f32; ink_rgb[3]: f32; edge, crease: f32 | 46 | 1.9 |

- **[SPEC-L.6.1]** I en lista hör `TOON` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE` och `RELIEF` och före dess `BEND`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver en `LOOK`: `dl_toon` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK`, när den redan har en `TOON` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE` eller `RELIEF`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade` eller `dl_relief` efter en `TOON` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1 och SPEC-I.2.1 säger.
- **[SPEC-L.6.2]** `dl_toon(ptr)` är ny i 1.9 med signaturen ovan, den sextiosjätte importen i förteckningen, och läser 48 byte vid `ptr`, little-endian: `bands: i32`, `soft: f32`, `shadow[3]: f32`, `flat: f32`, `ink: f32`, `ink_rgb[3]: f32`, `edge: f32` och `crease: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.6.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, när `bands` inte är 0–4, när ett av talen inte är ändligt, när `soft` inte ligger i 0–0,25, en kanal i `shadow` inte i 0–2, `flat` inte i 0–1, `ink` inte i 0–4, en kanal i `ink_rgb` inte i 0–1, `edge` inte i 0,001–1 eller `crease` inte i 0–180. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.6.3]** `TOON` är opkod 0x18 med fälten ovan i den ordningen, little-endian, 46 byte med opkoden, och skapas bara av `dl_toon`, med värdena som den prövade dem (`bands` som en byte).
- **[SPEC-L.6.4]** Den som ritar litar inte på listan: inget lager ritas när listans `TOON` inte står som SPEC-L.6.1 säger, när den har fler än en, eller när ett värde i den bryter mot SPEC-L.6.2.
- **[SPEC-L.6.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `TOON` med dess `SCENE`, före dess `MESH`, som `SHADE` (SPEC-I.2.7).

### L.7 Hur ritstilen ritas

Reglerna lägger till D.7, H.3, I.3 och L.3 och gäller som dem (SPEC-D.7.7): SPEC-L.7.1–L.7.4 är skrivna
i reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3. De gäller varje `MESH` och
`BEND` som inte är `olyst` i en lista med en `TOON`; `GLASS`, `SPARKS` och `TRAIL` ritas som förut.
SPEC-L.7.5 räknar i heltal och gäller hela lagrets bild, med allt som ritats i den. `k` är `bands`,
`h = soft · k` och `s` skalan.

- **[SPEC-L.7.1]** Toner: med `k ≥ 1` ersätts solens faktor `max(0, n·l) · S` i SPEC-D.7.4 av `T(max(0, n·l) · S)` och varje ljus faktor `max(0, n·l)` i SPEC-H.3.1 av `T(max(0, n·l))`, där för `x` i 0–1 `u = k · x + ½`, `j = ⌊u⌋`, `f = u − j`, `w = clamp((f − 1 + h) / h, 0, 1)` när `h > 0` och annars 0, och `T(x) = min(1, (j + w) / k)`. Glansens term `max(0, n·h)^(8 + 120·gloss)` i SPEC-D.7.4 och SPEC-H.3.1 blir 1 där den är minst ½ och annars 0. Med `k = 0` gäller SPEC-D.7.4 och SPEC-H.3.1 som de står.
- **[SPEC-L.7.2]** Skuggsidans färg och ljuset från himlen: med `k ≥ 1` multipliceras himlens och markens term `sky · up + ground · down` i SPEC-D.7.4, för varje kanal `c`, med `shadow_c + (1 − shadow_c) · T(max(0, n·l) · S)`; och för varje `k` är `up = ½ + ½ · (1 − flat) · n.y` och `down = ½ − ½ · (1 − flat) · n.y` före skuggan i vrår (SPEC-I.3.3), som multiplicerar dem som förut.
- **[SPEC-L.7.3]** Linjer: med `ink` över 0 ritar listan förpasset i SPEC-I.3.1 också när den saknar `SHADE` eller dess `ao_strength` och `shafts` är 0, med dess `BEND` som de `MESH` de vore (SPEC-L.3.1). En pixel `p` med en yta, djupet `z` och normalen `N` i förpasset är en kant när en av de fyra pixlarna `q` bredvid den, `(x ± 1, y)` och `(x, y ± 1)`, i fönstret saknar yta, har ett djup `z_q` med `z_q · e > 1 + edge`, eller, med `crease` över 0, har `z_q ≥ z · (1 − edge)` och en normal `N_q` med `N·N_q < cos(crease°)`. Där är `e = min(1/z, 2/z − 1/z_o)`, med `z_o` djupet i pixeln `o` på andra sidan `p` från `q`, och `e = 0` när `o` inte är i fönstret; utan yta i `o` är `p` en kant ändå. Längs en plan yta är `1/z` rät i fönstret, så `1/e` är djupet där ytan genom `o` och `p` går vidare, och en mark som ögat ser snett ända mot horisonten är ingen kant. Med `W = max(1, ⌊ink · s + ½⌋)` ligger pixeln `(x, y)` på en linje när en kant `(x', y')` uppfyller `−⌊(W − 1) / 2⌋ ≤ x − x' ≤ ⌈(W − 1) / 2⌉` och detsamma för `y`.
- **[SPEC-L.7.4]** Linjerna ritas in i lagret när listans `MESH`, `BEND` och `MANY` som inte är `olyst` har ritats: varje prov (SPEC-D.7.2) i en pixel på en linje får färgen `(ink_rgb − R) / exposure` per kanal i stället för sin, och det mindre av sitt djup och linjens; `R` är det solstrålarna lägger till i pixeln (SPEC-I.3.7), 0 utan dem, och med `exposure` 0 är färgen 0. Den får vara under 0 och kläms inte som SPEC-H.3.3 säger för andra färger. En linje som inget täcker får så just `ink_rgb` som sitt `P` i SPEC-H.3.3: den är tusch i bildens ljus, och varken exponeringen eller strålarna ljusar upp den. Linjens djup är SPEC-D.7.2:s för det minsta `z` i förpasset bland de kanter `(x', y')` som gör pixeln till en på en linje (SPEC-L.7.3). Sedan ritas listans `olyst` `MESH`, `BEND` och `MANY` i listans ordning, och efter dem `WATER`, `GLASS`, `SPARKS` och `TRAIL` som förut. Det som står framför en linje täcker den alltså, och det som är genomskinligt lägger sig över den; det som står bakom den gör det inte. SPEC-H.3.3 till SPEC-H.3.5 och SPEC-I.3.8 gäller sedan för den som för allt annat i bilden. I spegelbilden (SPEC-L.23.1) finns inga linjer, och en lista utan linjer ritas i listans ordning.
- **[SPEC-L.7.5]** Jämna kanter: i en lista med en `TOON` jämnas trappstegen längs bildens kanter när lagrets pixlar är avrundade till 8 bitar (SPEC-H.3.5, SPEC-I.3.8) och innan listans 2D-del ritas. Allt räknas i heltal av pixlarna som de var före, en pixel utanför fönstret är den närmaste i det, och en pixels ljus är `77·r + 150·g + 29·b` av dess byte. För en pixel med ljuset `m`, med `n`, `s`, `v` och `ö` ovanför, nedanför, till vänster och till höger och `nv`, `nö`, `sv` och `sö` snett emot, gäller i ordning: (1) skiljer det största och det minsta av `m`, `n`, `s`, `v` och `ö` mindre än det större av 3 200 och `⌊största / 8⌋`, är pixeln som den var; (2) kanten ligger längs raden när `|nv + sv − 2v| + 2·|n + s − 2m| + |nö + sö − 2ö| ≥ |nv + nö − 2n| + 2·|v + ö − 2m| + |sv + sö − 2s|` och annars längs kolumnen, och pixelns två sidor är `n` och `s` respektive `v` och `ö`; (3) för varje sida, i den ordningen, med ljuset `q`, där `|q − m|` är över 0 och minst hälften av den andra sidans, är `d₋` och `d₊` de minsta tal 1–12 så att pixeln så många steg bort längs kanten åt vänster eller uppåt, och åt höger eller nedåt, har ett ljus `a` med `2·|a − m| ≥ |q − m|` eller dess granne på sidans håll ett ljus `b` med `2·|b − q| ≥ |q − m|`, och 12 utan en sådan; vid den närmaste av de två, den första när de är lika, ligger `a`, `b` och `c`, ljuset i grannen på motsatt håll, på sidans håll när två gånger ljuset är minst `m + q` och `m < q`, eller mindre än `m + q` och `m > q`, och sidan räknas bara när `a` och `b` gör det och `c` inte: ett steg på en pixel, inte ett hörn; `k = d₋ + d₊ − 1` och `u = k + 1 − 2·min(d₋, d₊)`; (4) av de sidor som räknas och har `u > 0` tas den med störst `u / k`, den första när de är lika, och varje kanal `x` av pixeln blir `x + ⌊((y − x)·u + k) / 2k⌋` med `y` samma kanal i grannen på den sidan. Finns ingen sådan sida är pixeln som den var. Räkningen är i heltal, så varje klient får samma byte ur samma bild.

### L.8 Skärpedjup

3D-lagret kan ritas som genom en kameras lins: skarpt på ett avstånd från ögat och allt mjukare
framför och bakom det, så att det som står långt bort i en stor bild blir en bakgrund. Det mjuka
räknas ur förpasset i SPEC-I.3.1, som har djupet i varje pixel, och vägs så att det som är skarpt
inte smetas ut över det som är mjukt bakom det. `FOCUS` kräver ingen capability, och inget i bilaga
D, H, I eller L.2–L.7 ändras utom att `BEND` får stå efter en `FOCUS` (SPEC-L.2.3): en lista utan den
ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 67 | `dl_focus(ptr: i32) -> i32` | `(i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x19 | `FOCUS` | distance, sharp, range, blur: f32; size: u8 | 18 | 1.9 |

- **[SPEC-L.8.1]** I en lista hör `FOCUS` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF` och `TOON` och före dess `BEND`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver en `LOOK`: `dl_focus` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK`, när den redan har en `FOCUS` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF` eller `TOON`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief` eller `dl_toon` efter en `FOCUS` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1 och SPEC-L.6.1 säger.
- **[SPEC-L.8.2]** `dl_focus(ptr)` är ny i 1.9 med signaturen ovan, den sextiosjunde importen i förteckningen, och läser 20 byte vid `ptr`, little-endian: `distance: f32`, `sharp: f32`, `range: f32`, `blur: f32` och `size: i32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.8.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, när ett av talen inte är ändligt, när `distance` eller `sharp` inte ligger i 0–1 000 000, `range` inte i 0,001–1 000 000, `blur` inte i 0–1 eller `size` inte är 1–4. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.8.3]** `FOCUS` är opkod 0x19 med fälten ovan i den ordningen, little-endian, 18 byte med opkoden, och skapas bara av `dl_focus`, med värdena som den prövade dem (`size` som en byte).
- **[SPEC-L.8.4]** Den som ritar litar inte på listan: inget lager ritas när listans `FOCUS` inte står som SPEC-L.8.1 säger, när den har fler än en, eller när ett värde i den bryter mot SPEC-L.8.2.
- **[SPEC-L.8.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `FOCUS` med dess `SCENE`, före dess `MESH`, som `SHADE` (SPEC-I.2.7).

### L.9 Hur skärpedjupet ritas

Reglerna lägger till D.7, H.3, I.3, L.3 och L.7 och gäller som dem (SPEC-D.7.7): de är skrivna i reella
tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3. De gäller en lista med en
`FOCUS` vars `blur` är över 0; med `blur` 0 ritas lagret som utan den. `(x, y)` är en pixel, `x`
kolumner från vänster och `y` rader uppifrån, och `n` är `size`.

- **[SPEC-L.9.1]** Avståndet: listan ritar förpasset i SPEC-I.3.1 också när den saknar `SHADE` eller dess `ao_strength` och `shafts` är 0 och saknar en `TOON` med `ink` över 0, med dess `BEND` som de `MESH` de vore (SPEC-L.3.1). Pixelns avstånd `d` är `z` när den har en yta och annars `SCENE`s `far`, och den är mjuk med talet `t = blur · clamp((|d − distance| − sharp) / range, 0, 1)`.
- **[SPEC-L.9.2]** Det mjuka: av `P`, pixelns färg i SPEC-H.3.3 efter solstrålarna (SPEC-I.3.7) och före glöden, görs storlek 0 med två delar i varje punkt, `C0 = t · P` per kanal och `w0 = t`, och storlek 1 till `n` som glödens i SPEC-H.3.4: varje storlek hälften av den före, varje punkt medelvärdet av de fyra i storleken före, ett index utanför ersatt av det sista, för `C` och `w` var för sig. Storlek `n` suddas sedan med vikterna `(1, 4, 6, 4, 1) / 16`, först längs raderna och sedan längs kolumnerna, med index utanför ersatta av det närmaste, till `Cn` och `wn`.
- **[SPEC-L.9.3]** Pixeln `(x, y)` läser `Cn` och `wn` bilinjärt i punkten `((x + ½) / 2^n − ½, (y + ½) / 2^n − ½)` som glödens storlekar läses i SPEC-H.3.4, till `C` och `w`. Med `w > 0` får pixeln `P' = P + t · (C / w − P)` per kanal och annars `P' = P`, så att en skarp pixel inte bidrar till det mjuka och en mjuk pixel bara blandas med andra mjuka.
- **[SPEC-L.9.4]** `P'` ersätter `P` i resten av SPEC-H.3.3 till SPEC-H.3.5 och i SPEC-I.3.8: glöden räknas av `P'`, och tonkurvan, bildens färg och skärpan som förut. Listans 2D-del ritas ovanpå som utan lager.

### L.10 Kantljus

En figur i motljus får en ljus kant där solen når förbi den, som i en film där solen står bakom
det man ser. Kanten ges per bild, så att en sida kan ge sina figurer den och inte däcket eller
marken, vars ytor också ses snett långt bort. `RIM` kräver ingen capability, och inget i bilaga D,
H, I eller L.2–L.9 ändras utom att `BEND` får stå efter en `RIM` (SPEC-L.2.3): en lista utan den
ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 68 | `dl_rim(ptr: i32) -> i32` | `(i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1A | `RIM` | image: u16; strength, width: f32 | 11 | 1.9 |

- **[SPEC-L.10.1]** I en lista hör `RIM` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON` och `FOCUS` och före dess `BEND`, `GLASS`, `SPARKS` och `TRAIL`, högst 64 och högst en för varje bild. Den kräver en `LOOK`: `dl_rim` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS` eller `RIM`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon` eller `dl_focus` efter en `RIM` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1 och SPEC-L.8.1 säger.
- **[SPEC-L.10.2]** `dl_rim(ptr)` är ny i 1.9 med signaturen ovan, den sextioåttonde importen i förteckningen, och läser 12 byte vid `ptr`, little-endian: `image: i32`, `strength: f32` och `width: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.10.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `RIM`; `E_ARG` när byten inte ligger i modulens minne eller `image` är 0; `E_RESOURCE` när `image` inte är en resurs i paketet; `E_ARG` när listan redan har en `RIM` för bilden, när ett av talen inte är ändligt, när `strength` inte ligger i 0–16 eller `width` inte i 0,01–1. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.10.3]** `RIM` är opkod 0x1A med fälten ovan i den ordningen, little-endian, 11 byte med opkoden, och skapas bara av `dl_rim`, med värdena som den prövade dem (`image` som två byte).
- **[SPEC-L.10.4]** Den som ritar litar inte på listan: inget lager ritas när listans `RIM` inte står som SPEC-L.10.1 säger, när den har fler än 64 eller två för samma bild, eller när ett värde i en av dem bryter mot SPEC-L.10.2. En `RIM` vars bild inte finns gäller ingen `MESH`.
- **[SPEC-L.10.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `RIM` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.11 Hur kantljuset ritas

Reglerna lägger till D.7, H.3, I.3, L.3 och L.7 och gäller som dem (SPEC-D.7.7): de är skrivna i
reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.11.1]** Varje `MESH` och `BEND` som inte är `olyst` och vars bild har en `RIM` i listan får till färgen i SPEC-D.7.4, efter ljusen (SPEC-H.3.1) och före dimman, `strength · sun · r² · max(0, −v·l)` per kanal, där `n`, `v` och `l` är som i SPEC-D.7.4 och SPEC-H.3.3, med reliefens normal (SPEC-I.3.6), och `r = clamp((width − |n·v|) / width, 0, 1)`: ljust där ytan står på kant mot ögat och solen står bakom den, och inte på en yta som ses från baksidan. `GLASS`, `SPARKS` och `TRAIL` får inget kantljus.

### L.12 Luft

Diset i en hamn ligger lågt: tätt över vattnet och kajen och tunt högre upp, så att himlen över
det har sina färger. Dimman i SPEC-D.7.6 och diset mot solen i SPEC-H.3.3 räknas efter avståndet
ensamt; `AIR` låter dem tunnas ut med höjden. `AIR` kräver ingen capability, och inget i bilaga D,
H, I eller L.2–L.11 ändras utom att `BEND` får stå efter en `AIR` (SPEC-L.2.3): en lista utan den
ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 69 | `dl_air(ptr: i32) -> i32` | `(i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1B | `AIR` | base, falloff: f32 | 9 | 1.9 |

- **[SPEC-L.12.1]** I en lista hör `AIR` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS` och `RIM` och före dess `BEND`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver en `LOOK`: `dl_air` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK`, när den redan har en `AIR` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS` eller `RIM`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus` eller `dl_rim` efter en `AIR` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1 och SPEC-L.10.1 säger.
- **[SPEC-L.12.2]** `dl_air(ptr)` är ny i 1.9 med signaturen ovan, den sextionionde importen i förteckningen, och läser 8 byte vid `ptr`, little-endian: `base: f32` och `falloff: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.12.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när byten inte ligger i modulens minne, när ett av talen inte är ändligt, när `base` inte ligger i −1 048 576–1 048 576 eller `falloff` inte i 0,001–1 048 576. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.12.3]** `AIR` är opkod 0x1B med fälten ovan i den ordningen, little-endian, 9 byte med opkoden, och skapas bara av `dl_air`, med värdena som den prövade dem.
- **[SPEC-L.12.4]** Den som ritar litar inte på listan: inget lager ritas när listans `AIR` inte står som SPEC-L.12.1 säger, när den har fler än en, eller när ett värde i den bryter mot SPEC-L.12.2.
- **[SPEC-L.12.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `AIR` med dess `SCENE`, före dess `MESH`, som `GRADE` (SPEC-I.2.7).

### L.13 Hur luften ritas

Reglerna lägger till D.7 och H.3 och gäller som dem (SPEC-D.7.7): de är skrivna i reella tal, och
hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.13.1]** I en lista med en `AIR` multipliceras dimmans andel i en punkt `p` i världen av en `MESH`, `BEND`, `GLASS`, `SPARKS` eller `TRAIL` (SPEC-D.7.6) med `exp(−max(0, p.y − base) / falloff)`: dimman och diset mot solen (SPEC-H.3.3) ligger som förut under höjden `base` och tunnas ut över den, till en del av `1/e` för varje `falloff` uppåt. Där inget ritas är bilden `clear` som förut.

### L.14 Vatten

Havet i en hamn är inte en blank skiva: små vågor bryter himlen i det, och solen ritar en gata av
glitter mot ögat. `WATER` ritar en modell som vatten: upp till fyra vågor ger varje punkt en normal
vid tiden `time` som sidan ger, och ytan speglar himlen och solen efter hur snett den ses. Inga hörn
flyttas, och ingen klocka finns i klienten: samma `time` ger samma bild. `WATER` kräver ingen
capability, och inget i bilaga D, H, I eller L.2–L.13 ändras: en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 70 | `dl_water(model: i32, ptr: i32) -> i32` | `(i32, i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1C | `WATER` | model: u32; m[12]: f32; colour[3]: f32; time: f32; wave[4]: angle, length, height, speed: f32 | 133 | 1.9 |

- **[SPEC-L.14.1]** I en lista hör `WATER` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND`, `CLOUDS`, `BEND` och `MANY` och före dess `GLASS`, `SPARKS` och `TRAIL`, högst 16. Den kräver en `LOOK`: `dl_water` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND`, `CLOUDS`, `BEND`, `MANY` eller `WATER`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror`, `dl_far`, `dl_sheer`, `dl_wind`, `dl_clouds`, `dl_bend` eller `dl_many` efter en `WATER` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.2.3, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.16.1, SPEC-L.18.1, SPEC-L.20.1, SPEC-L.22.1, SPEC-L.24.1, SPEC-L.26.1, SPEC-L.28.1 och SPEC-L.30.1 säger. Gränserna i SPEC-D.4.3 räknar varje `WATER` som en `MESH`, med sin modells trianglar och hörn.
- **[SPEC-L.14.2]** `dl_water(model, ptr)` är ny i 1.9 med signaturen ovan, den sjuttionde importen i förteckningen, och läser 128 byte vid `ptr`, little-endian: matrisen `m[12]: f32` rad för rad (3 × 4, från modellen till världen), `colour[3]: f32`, `time: f32` och fyra vågor om fyra `f32`, `angle`, `length`, `height` och `speed`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.14.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2), enligt SPEC-D.4.3, eller när den redan har 16 `WATER`; `E_ARG` när byten inte ligger i modulens minne eller `model` inte är en levande modells id; `E_ARG` när ett av talen inte är ändligt, när ett tal i matrisen eller `time` har ett belopp över 2^20, när en kanal i `colour` inte ligger i 0–4, eller när en våg har ett `angle` med belopp över 1 000, en `length` utanför 0,01–100 000, en `height` utanför 0–1 000 eller en `speed` med belopp över 100 000. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.14.3]** `WATER` är opkod 0x1C med fälten ovan i den ordningen, little-endian, 133 byte med opkoden, och skapas bara av `dl_water`, med värdena som den prövade dem.
- **[SPEC-L.14.4]** Den som ritar litar inte på listan: inget lager ritas när listans `WATER` inte står som SPEC-L.14.1 säger eller är fler än 16; och en `WATER` ritas inte när dess modell inte finns hos den som ritar eller ett värde bryter mot SPEC-L.14.2. Listans övriga opkoder ritas ändå.
- **[SPEC-L.14.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `WATER` efter dess `MESH` och `BEND` och före dess `GLASS`, i listans ordning. En `WATER` som inte ryms ritas inte, och inte heller något efter den, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3), som för en `MESH`.

### L.15 Hur vattnet ritas

Reglerna lägger till D.7, H.3, I.3 och L.13 och gäller som dem (SPEC-D.7.7): de är skrivna i reella
tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.15.1]** En `WATER` ritas efter listans alla `MESH` och `BEND` och före dess `GLASS`, i listans ordning, som en `MESH` av sin modell med matrisen `m`, utan bild, med `tint` 1, `gloss` 0, som tar emot skugga och inte kastar den och inte är `olyst` (SPEC-D.7.1, SPEC-D.7.2): den skriver sitt djup. I förpasset (SPEC-I.3.1) ritas den som den `MESH`. Färgen i en punkt är den i SPEC-L.15.3 i stället för den i SPEC-D.7.4 och SPEC-H.3.1; dimman (SPEC-D.7.6, SPEC-H.3.3, SPEC-L.13.1) läggs på som för en `MESH`. `RIM`, `RELIEF`, SPEC-L.7.1 och SPEC-L.7.2 gäller den inte; dess yta i förpasset ger linjer som andra ytor (SPEC-L.7.3), och den ritas efter dem (SPEC-L.7.4).
- **[SPEC-L.15.2]** Vågornas normal i en punkt `p` i världen: för varje våg med `height` över 0 är `k = 2π / length`, `d = (cos angle, sin angle)` och `θ = k · (d.x · p.x + d.y · p.z − speed · time)`, och `g = Σ height · k · cos θ · d`. Normalen är `n = normerad(−g.x, 1, −g.y)`, i världens koordinater: vattnet ligger i planet där `y` är uppåt, vad modellens matris än är.
- **[SPEC-L.15.3]** Med `v` och `l` som i SPEC-D.7.4, `S` solens faktor i punkten (SPEC-D.7.5, med modellens normal, och 0 där den normalen har `n·l ≤ 0`), `r = 2 · (n·v) · n − v`, `F = 0,02 + 0,98 · (1 − max(0, n·v))^5`, himlen i spegeln `R = sky · (½ + ½ · r.y) + ground · (½ − ½ · r.y)`, vattnets kropp `B = colour · (½ · (sky + ground) + sun · S · max(0, l.y))` och solens glitter `G = 8 · sun · S · max(0, r·l)^256` är färgen `B · (1 − F) + F · R + G` per kanal.

### L.16 Många av samma

En kaj har många tunnor och lådor, ett torg många människor, en skog många träd: samma modell
många gånger, var och en med sin matris. `MANY` ritar en modell `count` gånger med samma bild,
glans och flaggor och en matris och en färgton för varje instans, i en opkod. `MANY` kräver ingen
capability, och inget i bilaga D, H, I eller L.2–L.15 ändras utom att `BEND` och `WATER` får stå
efter en `MANY` (SPEC-L.2.3, SPEC-L.14.1): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 71 | `dl_many(model: i32, ptr: i32, count: i32) -> i32` | `(i32, i32, i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1D | `MANY` | model: u32; image: u16; gloss: f32; flags: u8; count: u16; instance[count]: m[12], tint[3]: f32 | 14 + 60 · count | 1.9 |

- **[SPEC-L.16.1]** I en lista hör `MANY` till 3D-delen (SPEC-D.4.2) och står där en `BEND` får stå: efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND` och `CLOUDS`, i vilken ordning som helst med dess `BEND`, och före dess `WATER`, `GLASS`, `SPARKS` och `TRAIL`. `dl_many` ger `E_DL_STATE` när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER`, `WIND`, `CLOUDS`, `BEND` eller `MANY`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror`, `dl_far`, `dl_sheer`, `dl_wind` eller `dl_clouds` efter en `MANY` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1, SPEC-L.20.1, SPEC-L.22.1, SPEC-L.24.1, SPEC-L.26.1, SPEC-L.28.1 och SPEC-L.30.1 säger. Gränserna i SPEC-D.4.3 räknar en `MANY` som en `MESH`, och dess modell en gång för varje instans i trianglarna och hörnen; en lista har sammanlagt högst 65 536 instanser i sina `MANY`.
- **[SPEC-L.16.2]** `dl_many(model, ptr, count)` är ny i 1.9 med signaturen ovan, den sjuttioförsta importen i förteckningen, och läser `12 + 60 · count` byte vid `ptr`, little-endian: `image: i32`, `gloss: f32`, `flags: i32` och sedan `count` instanser om 60 byte, matrisen `m[12]: f32` rad för rad (3 × 4, från modellen till världen) och `tint[3]: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.16.1; `E_ARG` när `count` inte är 1–4 096; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2), enligt SPEC-D.4.3 eller när listans instanser med de här skulle vara fler än 65 536; `E_ARG` när byten inte ligger i modulens minne eller `model` inte är en levande modells id; `E_RESOURCE` när `image` inte är 0 och inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när `gloss` inte ligger i 0–1, när `flags` har en annan bit än 0, 1, 2 och 3 satt, när ett tal i en matris inte är ändligt med belopp högst 2^20 eller när en kanal i en `tint` inte ligger i 0–2. Bit 0, 1 och 2 är som för en `MESH`, och bit 3 är `utan linjer` (SPEC-L.17.2). Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.16.3]** `MANY` är opkod 0x1D med fälten ovan i den ordningen, little-endian, `14 + 60 · count` byte med opkoden, och skapas bara av `dl_many`, med värdena som den prövade dem (`image` och `count` som två byte, `flags` som en).
- **[SPEC-L.16.4]** Den som ritar litar inte på listan: inget lager ritas när listans `MANY` inte står som SPEC-L.16.1 säger, när dess instanser är fler än den tillåter, eller när en `MANY` har ett `count` som inte är 1–4 096; och en `MANY` ritas inte när dess modell inte finns, när dess bild inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024, eller när ett värde bryter mot SPEC-L.16.2. Listans övriga opkoder ritas ändå.
- **[SPEC-L.16.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): varje instans i listans ordning, med dess `MESH` och `BEND`. Den första instans som inte ryms ritas inte, och inte heller något efter den, och överskridandet levereras som `KIND_BUDGET` (SPEC-5.3.3), som för en `MESH`.

### L.17 Hur många av samma ritas

- **[SPEC-L.17.1]** En `MANY` ritas som `count` `MESH` i följd, i instansernas ordning, som D.7 och de senare reglerna säger för en `MESH`: instans `i` som en `MESH` med modellen `model`, matrisen och `tint` från instans `i`, och `image`, `gloss` och `flags` från opkoden. Varje instans är en `MESH` också för förpasset (SPEC-I.3.1), skuggkartan (SPEC-D.7.5) och en `RELIEF`, `RIM`, `MATTER`, `CUT`, `SHEER` eller `WIND` för dess bild, och ritas i spegelbilden (SPEC-L.23.1) och den andra skuggkartan (SPEC-L.25.1) som en `MESH`.
- **[SPEC-L.17.2]** En `MANY` med biten `utan linjer` får inga linjer av sin egen (SPEC-L.7.3): en pixel vars yta i förpasset (SPEC-I.3.1) är en av dess instanser är ingen kant. En pixel med en annan yta är en kant mot dem som mot vilken yta som helst, så att en figur i högt gräs har sin linje och stråna inte. I en lista utan linjer ändrar biten ingenting.

### L.18 Material

En ytas bild säger dess färg; en andra bild kan säga var den glänser och var den lyser av sig
själv: blankt stål i ett läderbälte, en lykta vars rutor lyser, runor som glöder i en sten. `MATTER`
ger en bild en sådan andra bild, en karta, som också kan säga var ytan är av metall, för varje `MESH`, `BEND` och instans som har bilden.
`MATTER` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.17 ändras utom att `BEND`,
`MANY` och `WATER` får stå efter en `MATTER` (SPEC-L.2.3, SPEC-L.16.1, SPEC-L.14.1): en lista
utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 72 | `dl_matter(ptr: i32) -> i32` | `(i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1E | `MATTER` | image, map: u16; glow: f32 | 9 | 1.9 |

- **[SPEC-L.18.1]** I en lista hör `MATTER` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM` och `AIR` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst 64 och högst en för varje bild. Den kräver en `LOOK`: `dl_matter` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR` eller `MATTER`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim` eller `dl_air` efter en `MATTER` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1 och SPEC-L.12.1 säger.
- **[SPEC-L.18.2]** `dl_matter(ptr)` är ny i 1.9 med signaturen ovan, den sjuttioandra importen i förteckningen, och läser 12 byte vid `ptr`, little-endian: `image: i32`, `map: i32` och `glow: f32`. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.18.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `MATTER`; `E_ARG` när byten inte ligger i modulens minne eller `image` eller `map` är 0; `E_RESOURCE` när `image` inte är en resurs i paketet eller `map` inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när `map` inte är kvadratisk med en sida som är en 2-potens högst 1024, när listan redan har en `MATTER` för `image`, eller när `glow` inte är ett ändligt tal i 0–64. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.18.3]** `MATTER` är opkod 0x1E med fälten ovan i den ordningen, little-endian, 9 byte med opkoden, och skapas bara av `dl_matter`, med värdena som den prövade dem (`image` och `map` som två byte).
- **[SPEC-L.18.4]** Den som ritar litar inte på listan: inget lager ritas när listans `MATTER` inte står som SPEC-L.18.1 säger, när den har fler än 64 eller två för samma bild, eller när en har `image` eller `map` 0 eller ett `glow` som bryter mot SPEC-L.18.2. En `MATTER` vars bild eller karta inte finns, inte är avkodad eller inte är kvadratisk med en sida som är en 2-potens högst 1024 gäller ingen `MESH`.
- **[SPEC-L.18.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `MATTER` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.19 Hur materialet ritas

Reglerna lägger till D.7, H.3, I.3 och L.7 och gäller som dem (SPEC-D.7.7): de är skrivna i reella
tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.19.1]** I en punkt av en `MESH` eller `BEND` som inte är `olyst` och vars bild har en `MATTER` som gäller läses kartan i punktens bildkoordinater som bilden läses (SPEC-D.7.3 och SPEC-H.3.3, trilinjärt och i linjärt ljus, med sin egen sida, och utan `sharp` i SPEC-I.3.5), till `(k_r, k_g, k_b)`. Glansen `gloss` i SPEC-D.7.4, SPEC-H.3.1, SPEC-H.3.3 och SPEC-L.7.1 är där `gloss · k_r`, och till färgen läggs före dimman `glow · k_b · B` per kanal, där `B` är punktens färg från bilden, hörnet och `tint` (SPEC-D.7.3), så att det som lyser har sin egen färg.
- **[SPEC-L.19.2]** Metall: med `m = k_g` i samma punkt multipliceras `B` med `1 − m` i solens, himlens och markens ljus i SPEC-D.7.4 och SPEC-L.7.2 och i varje ljus i SPEC-H.3.1, och glansens termer, solens i SPEC-D.7.4, ljusens i SPEC-H.3.1 och himlens i SPEC-H.3.3, multipliceras per kanal med `1 − m + m · B`: metall har ingen egen ljus färg av solen och himlen, och dess glans har dess färg. Skenet i SPEC-L.19.1 räknas med `B` som det står.

### L.20 Urklipp

En bilds alfa kan säga var ytan inte finns: löv på en gren, ett segel med trasig kant, rep, hår, ett
staket. `CUT` ger en bild en kant i alfan: där alfan är under kanten finns ingen yta, varken i bilden,
i förpasset eller i skuggkartan, för varje `MESH`, `BEND` och instans som har bilden, så att en platta
blir ett löv som också kastar ett lövs skugga. `CUT` kräver ingen capability, och inget i bilaga D, H,
I eller L.2–L.19 ändras utom att `BEND`, `MANY` och `WATER` får stå efter en `CUT` (SPEC-L.2.3,
SPEC-L.16.1, SPEC-L.14.1): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 73 | `dl_cut(image: i32, edge: f32) -> i32` | `(i32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x1F | `CUT` | image: u16; edge: f32 | 7 | 1.9 |

- **[SPEC-L.20.1]** I en lista hör `CUT` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR` och `MATTER` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst 64 och högst en för varje bild. Den kräver ingen `LOOK`: `dl_cut` ger `E_DL_STATE` utan öppen lista, när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER` eller `CUT`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air` eller `dl_matter` efter en `CUT` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1 och SPEC-L.18.1 säger.
- **[SPEC-L.20.2]** `dl_cut(image, edge)` är ny i 1.9 med signaturen ovan, den sjuttiotredje importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.20.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `CUT`; `E_ARG` när `image` är 0; `E_RESOURCE` när `image` inte är en resurs i paketet; `E_ARG` när listan redan har en `CUT` för bilden eller när `edge` inte är ett ändligt tal i 0,01–1. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.20.3]** `CUT` är opkod 0x1F med fälten ovan i den ordningen, little-endian, 7 byte med opkoden, och skapas bara av `dl_cut`, med värdena som den prövade dem (`image` som två byte).
- **[SPEC-L.20.4]** Den som ritar litar inte på listan: inget lager ritas när listans `CUT` inte står som SPEC-L.20.1 säger, när den har fler än 64 eller två för samma bild, eller när en har `image` 0 eller ett `edge` som bryter mot SPEC-L.20.2. En `CUT` vars bild inte finns gäller ingen `MESH`.
- **[SPEC-L.20.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `CUT` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.21 Hur urklippet ritas

Reglerna lägger till D.7, H.3, I.3 och L.17 och gäller som dem (SPEC-D.7.7): de är skrivna i reella
tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.21.1]** En `MESH`, `BEND` eller instans som inte är en `WATER` och vars bild har en `CUT` i listan ritar i en pixel bara där `α ≥ e`, där `α` är bildens alfa `b / 255`, utan omräkning från sRGB, läst i pixelns mitt som bildens färg läses där (SPEC-D.7.3, och med `sharp` som SPEC-I.3.5 säger), och `e` är kanten där. I bildens egen storlek är kanten `edge`. I en mindre storlek är alfat ett medelvärde, och kanten är den som lämnar kvar en så lika stor del av bilden som storleken tillåter. Storleken läses då på fyra ställen i varje texel, mot vart och ett av dess hörn: `⌊(9p + 3q + 3r + s + 8) / 16⌋`, där `p` är texelns alfa, `q` och `r` alfat i de två texlar som delar en sida med den vid hörnet och `s` alfat i den som bara delar hörnet, upprepade som i SPEC-D.7.3. Kanten är `(b + b') / 510`, där `b` är det av värdena över 0 för vilket andelen av värdena om minst `b` ligger närmast andelen av bildens egna texlar med `α ≥ edge`, det största av dem när flera ligger lika nära, och `b'` är det största värdet under `b`, eller 0 när inget finns. Har ingen av bildens egna texlar `α ≥ edge`, eller storleken inget värde över 0, är kanten `edge`. Läses bilden mellan två storlekar är `e` lika långt mellan deras kanter. Så blir ett staket glesare i pixlar på håll men försvinner inte medan dess skugga ligger kvar. Där `α < e` får inget av pixelns prover triangelns färg eller djup (SPEC-D.7.2): de har det de hade, som om triangeln inte täckte dem.
- **[SPEC-L.21.2]** I förpasset (SPEC-I.3.1) vinner en sådan `MESH`, `BEND` eller instans en pixel bara där `α ≥ e`, med `α` läst i pixelns mitt som SPEC-D.7.3 läser bilden, utan `sharp`, och `e` som SPEC-L.21.1 säger för de storlekarna. I skuggkartan (SPEC-D.7.5) täcker den en texel bara där `α ≥ edge`, med `α` läst bilinjärt i bildens egen storlek (storlek 0, upprepad som i SPEC-D.7.3) i bildkoordinaterna i texelns mitt, som där interpoleras linjärt över triangeln i kartan.

### L.22 Spegling

Vatten speglar det som står över det: ett skepp vid kajen, husen, fyren. `WATER` speglar himlen
(SPEC-L.15.3); `MIRROR` ger det också det som står i lagret. Listan ritar då en spegelbild av sina
`MESH` sedda genom vattnets plan, och vattnet läser den där det speglar, flyttad lite av vågorna.
`MIRROR` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.21 ändras utom att
`BEND`, `MANY` och `WATER` får stå efter en `MIRROR` (SPEC-L.2.3, SPEC-L.16.1, SPEC-L.14.1): en
lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 74 | `dl_mirror(height: f32, ripple: f32) -> i32` | `(f32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x20 | `MIRROR` | height, ripple: f32 | 9 | 1.9 |

- **[SPEC-L.22.1]** I en lista hör `MIRROR` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER` och `CUT` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver en `LOOK`: `dl_mirror` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER` eller `CUT`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter` eller `dl_cut` efter en `MIRROR` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1 och SPEC-L.20.1 säger, och så gör en andra `dl_mirror`.
- **[SPEC-L.22.2]** `dl_mirror(height, ripple)` är ny i 1.9 med signaturen ovan, den sjuttiofjärde importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.22.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när `height` inte är ett ändligt tal med belopp högst 2^20 eller `ripple` inte är ett ändligt tal i 0–64. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.22.3]** `MIRROR` är opkod 0x20 med fälten ovan i den ordningen, little-endian, 9 byte med opkoden, och skapas bara av `dl_mirror`, med värdena som den prövade dem.
- **[SPEC-L.22.4]** Den som ritar litar inte på listan: inget lager ritas när listans `MIRROR` inte står som SPEC-L.22.1 säger, när den har mer än en eller saknar `LOOK`, eller när ett värde bryter mot SPEC-L.22.2.
- **[SPEC-L.22.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `MIRROR` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7), och spegelbildens polygoner med den `MESH` eller `BEND` de är av.

### L.23 Hur speglingen ritas

Reglerna lägger till D.7, H.3, I.3, L.7, L.15 och L.17 och gäller som dem (SPEC-D.7.7): de är skrivna
i reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.23.1]** En lista med en `MIRROR` ritar en spegelbild innan lagret ritas: varje `MESH` och `BEND` som ritas (SPEC-D.4.1) och inte är en `WATER`, i listans ordning, i fyra prover per pixel som D.7 och de senare reglerna säger för bilden, med tre skillnader. Ögat ser världen genom spegeln: `view` är `view · S`, där `S` tar `(x, y, z)` till `(x, 2 · height − y, z)`, och ögat i världen (SPEC-H.3.3) är `S` av ögat. Ett prov får triangelns färg och djup bara där punkten i världen i pixelns mitt har `y ≥ height`. Skuggan i hörn (SPEC-I.3.3) är 1. Spegelbildens pixel har färgen `P`, summan av färgerna i de prover som fick en triangel delad med 4, och täckningen `a`, antalet sådana prover delat med 4.
- **[SPEC-L.23.2]** I en punkt av en `WATER` i en lista med en `MIRROR` är himlen i spegeln i SPEC-L.15.3 `P_q + (1 − a_q) · R`, med `R` som där och `q` spegelbildens pixel `(⌊x + ½ + ripple · s · n.x⌋, ⌊y + ½ + ripple · s · n.z⌋)`, varje koordinat klämd till fönstret, där `(x, y)` är punktens pixel, räknad från fönstrets övre vänstra hörn, `s` skalan (SPEC-6.3.1) och `n` vågornas normal (SPEC-L.15.2).

### L.24 Skugga långt bort

En skuggkarta om 2048 × 2048 texlar räcker för skarpa skuggor nära ögat eller för skuggor långt
bort, inte för båda: på ett däck vid en kaj har figurerna skarpa skuggor medan husen, fyren och
kajen inte har några. `FAR` ger listan en andra skuggkarta, större och grövre, som gäller där den
första inte når. `FAR` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.23 ändras
utom att `BEND`, `MANY` och `WATER` får stå efter en `FAR` (SPEC-L.2.3, SPEC-L.16.1, SPEC-L.14.1):
en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 75 | `dl_far(x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32` | `(f32, f32, f32, f32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x21 | `FAR` | x, y, z, radius, reach: f32 | 21 | 1.9 |

- **[SPEC-L.24.1]** I en lista hör `FAR` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT` och `MIRROR` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver ingen `LOOK`: `dl_far` ger `E_DL_STATE` utan öppen lista, när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT` eller `MIRROR`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut` eller `dl_mirror` efter en `FAR` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1, SPEC-L.20.1 och SPEC-L.22.1 säger, och så gör en andra `dl_far`.
- **[SPEC-L.24.2]** `dl_far(x, y, z, radius, reach)` är ny i 1.9 med signaturen ovan, den sjuttiofemte importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.24.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när ett tal inte är ändligt med belopp högst 2^20, eller när `radius` eller `reach` är mindre än 2^-20. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.24.3]** `FAR` är opkod 0x21 med fälten ovan i den ordningen, little-endian, 21 byte med opkoden, och skapas bara av `dl_far`, med värdena som den prövade dem.
- **[SPEC-L.24.4]** Den som ritar litar inte på listan: inget lager ritas när listans `FAR` inte står som SPEC-L.24.1 säger, när den har mer än en, eller när ett värde bryter mot SPEC-L.24.2.
- **[SPEC-L.24.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `FAR` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7), och den andra kartans polygoner med den `MESH` eller `BEND` de är av.

### L.25 Hur skuggan långt bort ritas

Reglerna lägger till D.7, I.3, L.15, L.17 och L.23 och gäller som dem (SPEC-D.7.7): de är skrivna
i reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.25.1]** En lista med en `FAR` ritar en andra skuggkarta före lagret, som SPEC-D.7.5, SPEC-L.3.1 och SPEC-L.21.2 säger för den första, med `shadow_c` ersatt av `(x, y, z)`, `shadow_r` av `radius` och `shadow_reach` av `reach`.
- **[SPEC-L.25.2]** En punkt som tar emot skugga och ligger utanför den första kartan (SPEC-D.7.5) men i den andra får sin skugga `S` ur den andra, som SPEC-D.7.5 och SPEC-I.3.4 säger för den första, med kartans egna mått: punkten flyttas längs normalen efter `radius` i stället för `shadow_r`, och marginalen är `reach / 1000`. En punkt utanför båda har `S = 1`. Det gäller också i spegelbilden (SPEC-L.23.1).

### L.26 Genomsken

Tunt tyg, löv och öron lyser när solen står bakom dem: ett segel i motljus är varmt och ljust,
inte grått. `SHEER` ger en bild genomsken, så att det som har bilden tar emot solens ljus också på
sin baksida. `SHEER` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.25 ändras
utom att `BEND`, `MANY` och `WATER` får stå efter en `SHEER` (SPEC-L.2.3, SPEC-L.16.1,
SPEC-L.14.1): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 76 | `dl_sheer(image: i32, amount: f32) -> i32` | `(i32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x22 | `SHEER` | image: u16; amount: f32 | 7 | 1.9 |

- **[SPEC-L.26.1]** I en lista hör `SHEER` till 3D-delen (SPEC-D.4.2) och står efter dess `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR` och `FAR` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst 64 och högst en för varje bild. Den kräver en `LOOK`: `dl_sheer` ger `E_DL_STATE` utan öppen lista, när listan inte har en `LOOK` eller när dess senaste opkod varken är `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR` eller `SHEER`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror` eller `dl_far` efter en `SHEER` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1, SPEC-L.20.1, SPEC-L.22.1 och SPEC-L.24.1 säger.
- **[SPEC-L.26.2]** `dl_sheer(image, amount)` är ny i 1.9 med signaturen ovan, den sjuttiosjätte importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.26.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `SHEER`; `E_ARG` när `image` är 0; `E_RESOURCE` när `image` inte är en resurs i paketet; `E_ARG` när listan redan har en `SHEER` för bilden eller när `amount` inte är ett ändligt tal i 0–4. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.26.3]** `SHEER` är opkod 0x22 med fälten ovan i den ordningen, little-endian, 7 byte med opkoden, och skapas bara av `dl_sheer`, med värdena som den prövade dem (`image` som två byte).
- **[SPEC-L.26.4]** Den som ritar litar inte på listan: inget lager ritas när listans `SHEER` inte står som SPEC-L.26.1 säger, när den har fler än 64 eller två för samma bild, eller när en har `image` 0 eller ett `amount` som bryter mot SPEC-L.26.2. En `SHEER` vars bild inte finns gäller ingen `MESH`.
- **[SPEC-L.26.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `SHEER` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.27 Hur genomskenet ritas

Reglerna lägger till D.7, H.3, I.3, L.7, L.17, L.19, L.23 och L.25 och gäller som dem
(SPEC-D.7.7): de är skrivna i reella tal, och hur nära dem en implementation ska ligga står i
SPEC-11.3.3.

- **[SPEC-L.27.1]** Varje `MESH`, `BEND` och instans som inte är `olyst` eller en `WATER` och vars bild har en `SHEER` i listan får till färgen i SPEC-D.7.4, före dimman, `amount · sun · S' · max(0, −n·l) · B` per kanal, där `n` och `l` är som i SPEC-D.7.4, med reliefens normal (SPEC-I.3.6), `B` punktens färg från bilden, hörnet och `tint` (SPEC-D.7.3), och `S'` skuggan i punkten som SPEC-D.7.5, SPEC-I.3.4 och SPEC-L.25.2 säger, med punkten flyttad längs ytans normal åt andra hållet, `−n` i stället för `n`. `S'` är 1 för det som inte tar emot skugga.

### L.28 Vind

Gräs, löv, segel och flaggor rör sig i vinden; en värld där inget rör sig ser stilla och död ut.
`WIND` låter vinden flytta hörnen hos det som har en bild, mer ju högre över sin fot de står, i
vågor som går över världen i vindens riktning. Sidan ger vindens styrka och riktning och var i sin
svängning den är, och klienten flyttar hörnen likadant i bilden, förpasset, skuggkartorna och
spegelbilden. `WIND` kräver ingen capability, och inget i bilaga D, H, I eller L.2–L.27 ändras
utom att `BEND`, `MANY` och `WATER` får stå efter en `WIND` (SPEC-L.2.3, SPEC-L.16.1,
SPEC-L.14.1): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 77 | `dl_wind(image: i32, x: f32, z: f32, phase: f32) -> i32` | `(i32, f32, f32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x23 | `WIND` | image: u16; x: f32; z: f32; phase: f32 | 15 | 1.9 |

- **[SPEC-L.28.1]** I en lista hör `WIND` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR` och `SHEER` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst 64 och högst en för varje bild. Den kräver ingen `LOOK`: `dl_wind` ger `E_DL_STATE` utan öppen lista, när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER` eller `WIND`. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror`, `dl_far` eller `dl_sheer` efter en `WIND` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1, SPEC-L.20.1, SPEC-L.22.1, SPEC-L.24.1 och SPEC-L.26.1 säger.
- **[SPEC-L.28.2]** `dl_wind(image, x, z, phase)` är ny i 1.9 med signaturen ovan, den sjuttiosjunde importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.28.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2) eller redan har 64 `WIND`; `E_ARG` när `image` är 0; `E_RESOURCE` när `image` inte är en resurs i paketet; `E_ARG` när listan redan har en `WIND` för bilden, när `x` eller `z` inte är ett ändligt tal i −1–1 eller när `phase` inte är ett ändligt tal i 0–6,2831855 (2π avrundat till närmaste f32). Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.28.3]** `WIND` är opkod 0x23 med fälten ovan i den ordningen, little-endian, 15 byte med opkoden, och skapas bara av `dl_wind`, med värdena som den prövade dem (`image` som två byte).
- **[SPEC-L.28.4]** Den som ritar litar inte på listan: inget lager ritas när listans `WIND` inte står som SPEC-L.28.1 säger, när den har fler än 64 eller två för samma bild, eller när en har `image` 0 eller ett `x`, `z` eller `phase` som bryter mot SPEC-L.28.2. En `WIND` vars bild inte finns gäller ingen `MESH`.
- **[SPEC-L.28.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `WIND` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.29 Hur vinden ritas

Reglerna lägger till D.7, I.3, L.17, L.21, L.23 och L.25 och gäller som dem (SPEC-D.7.7): de är
skrivna i reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.29.1]** Varje `MESH` och varje instans av en `MANY` (SPEC-L.17.1) vars bild har en `WIND` i listan ritas med sina hörn flyttade; en `BEND`, `WATER` eller `GLASS` flyttas inte. Ett hörn i punkten `p` i världen, matrisen gånger hörnet (SPEC-D.7.1), med höjden `h = p_y − t_y` över matrisens förflyttning `t` (dess fjärde kolumn), flyttas när `h > 0` och `(x, z) ≠ (0, 0)` till `p + (x, 0, z) · h · s`, där `a = (x · p_x + z · p_z) / √(x² + z²)` och `s = 0,5 + 0,35 · sin(phase − 0,8 · a) + 0,15 · sin(3 · phase − 2,3 · a + 1,7)`. Andra hörn står kvar. Hörnets normal, bildkoordinater och färg ändras inte.
- **[SPEC-L.29.2]** Det flyttade hörnet är hörnet överallt där det ritas: i bilden, i förpasset (SPEC-I.3.1), i skuggkartan (SPEC-D.7.5), i den andra skuggkartan (SPEC-L.25.1) och i spegelbilden (SPEC-L.23.1), med urklippet (L.21) som för det ostörda. Klippningen (SPEC-D.7.1) görs efter flytten.

### L.30 Molnskugga

Över en äng i solsken drar molnens skuggor fram, och under ett lövverk är ljuset prickigt: det är
det som gör en värld utomhus levande. `CLOUDS` lägger en bild över solens ljus, ställd längs solen
på marken och utdragen som sidan vill, så att det som tar emot skugga får mindre sol där bilden är
mörk. Sidan flyttar bilden för att låta molnen driva. `CLOUDS` kräver ingen capability, och inget i
bilaga D, H, I eller L.2–L.29 ändras utom att `BEND`, `MANY` och `WATER` får stå efter en `CLOUDS`
(SPEC-L.2.3, SPEC-L.16.1, SPEC-L.14.1): en lista utan den ritas som förut.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 78 | `dl_clouds(image: i32, scale: f32, x: f32, z: f32, strength: f32) -> i32` | `(i32, f32, f32, f32, f32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x24 | `CLOUDS` | image: u16; scale: f32; x: f32; z: f32; strength: f32 | 19 | 1.9 |

- **[SPEC-L.30.1]** I en lista hör `CLOUDS` till 3D-delen (SPEC-D.4.2) och står efter dess `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER` och `WIND` och före dess `BEND`, `MANY`, `WATER`, `GLASS`, `SPARKS` och `TRAIL`, högst en. Den kräver ingen `LOOK`: `dl_clouds` ger `E_DL_STATE` utan öppen lista, när listan inte har en `SCENE` eller när dess senaste opkod varken är `SCENE`, `MESH`, `LOOK`, `LIGHT`, `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `FAR`, `SHEER` eller `WIND`, så att en andra vägras. En `dl_mesh`, `dl_look`, `dl_light`, `dl_shade`, `dl_grade`, `dl_relief`, `dl_toon`, `dl_focus`, `dl_rim`, `dl_air`, `dl_matter`, `dl_cut`, `dl_mirror`, `dl_far`, `dl_sheer` eller `dl_wind` efter en `CLOUDS` ger `E_DL_STATE` som SPEC-D.4.2, SPEC-H.2.1, SPEC-I.2.1, SPEC-L.6.1, SPEC-L.8.1, SPEC-L.10.1, SPEC-L.12.1, SPEC-L.18.1, SPEC-L.20.1, SPEC-L.22.1, SPEC-L.24.1, SPEC-L.26.1 och SPEC-L.28.1 säger.
- **[SPEC-L.30.2]** `dl_clouds(image, scale, x, z, strength)` är ny i 1.9 med signaturen ovan, den sjuttioåttonde importen i förteckningen, och läser inget minne. Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` enligt SPEC-L.30.1; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_ARG` när `image` är 0; `E_RESOURCE` när `image` inte är en bild i paketet som går att avkoda (som för `dl_image`, SPEC-6.5.1); `E_ARG` när bilden inte är kvadratisk med en sida som är en 2-potens högst 1024, när `scale` inte är ett ändligt tal i 0,01–2^20, när `x` eller `z` inte är ett ändligt tal i 0–1 eller när `strength` inte är ett ändligt tal i 0–1. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.30.3]** `CLOUDS` är opkod 0x24 med fälten ovan i den ordningen, little-endian, 19 byte med opkoden, och skapas bara av `dl_clouds`, med värdena som den prövade dem (`image` som två byte).
- **[SPEC-L.30.4]** Den som ritar litar inte på listan: inget lager ritas när listans `CLOUDS` inte står som SPEC-L.30.1 säger, när den har fler än en, eller när den har `image` 0 eller ett tal som bryter mot SPEC-L.30.2. En `CLOUDS` vars bild inte finns, inte är kvadratisk eller inte har en sida som är en tvåpotens på högst 1024 gäller inte, och listan ritas som utan den.
- **[SPEC-L.30.5]** Lagret räknas mot rasteriseringens budget (SPEC-D.4.1) med klientens eget mått (SPEC-9.3.3): listans `CLOUDS` med dess `SCENE`, före dess `MESH`, som `RELIEF` (SPEC-I.2.7).

### L.31 Hur molnskuggan ritas

Reglerna lägger till D.7, I.3, L.15, L.23, L.25 och L.27 och gäller som dem (SPEC-D.7.7): de är
skrivna i reella tal, och hur nära dem en implementation ska ligga står i SPEC-11.3.3.

- **[SPEC-L.31.1]** I en lista med en `CLOUDS` som gäller får varje punkt `p` som tar emot skugga (SPEC-D.7.5) sin skugga `S` (SPEC-D.7.5, SPEC-I.3.4, SPEC-L.25.2) och `S'` (SPEC-L.27.1) gånger `k = 1 − strength · (1 − m)`, också när listan inte har något som kastar skugga och `S` därför är 1. `m` är medelvärdet av bildens röda, gröna och blå, som tal 0–1 ur byten, i punkten `(u, v) = ((p_x − l_x · p_y / l_y′) / scale + x, (p_z − l_z · p_y / l_y′) / scale + z)` i bildens bredder, där `l` är riktningen mot solen (SPEC-D.7.4) och `l_y′ = max(l_y, 1/16)`: `p` ställd längs solen på planet `y = 0`.
- **[SPEC-L.31.2]** Bilden läses upprepad och bilinjärt i sin egen storlek, storlek 0, med `(u, v)` och punkternas mitt som SPEC-D.7.3 säger och utan dess mindre storlekar.

### L.32 Paketets egna filer

Ett paket får bära rådata (SPEC-4.1.5), men en sida har bara kunnat rita paketets bilder: figurer,
banor och ljud har fått ligga i modulen, som har ett eget och mindre tak (SPEC-4.1.4). `res_read` låter sidan läsa sina egna rådatafiler när den behöver dem. Den kräver ingen
capability: innehållet är sidans eget, står i dess manifest med sin SHA-256 och är hämtat med den.
Inget i bilaga D, H, I eller L.2–L.31 ändras.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 79 | `res_read(id: i32, at: i32, dst_ptr: i32, max: i32) -> i32` | `(i32, i32, i32, i32) -> i32` | 1.9 |

- **[SPEC-L.32.1]** `res_read(id, at, dst_ptr, max)` är ny i 1.9 med signaturen ovan, den sjuttionionde importen i förteckningen. Resursen `id` (SPEC-4.5.1) ska vara rådata, `application/octet-stream` i manifestet. Med `max` över 0 kopieras `n = min(max, storleken − at)` byte ur filen från byte `at` till `dst_ptr`, och `n` returneras: 0 när `at` är filens slut. Med `max = 0` kopieras inget och `storleken − at` returneras, hur mycket som är kvar.
- **[SPEC-L.32.2]** Den prövar i den här ordningen och returnerar det första som gäller: `E_RESOURCE` när `id` inte är en resurs i paketet (0 är modulen själv) eller är en bild eller ett typsnitt; `E_ARG` när `at` är negativt eller större än filens storlek, när `dst_ptr` eller `max` är negativt eller när de `n` byten från `dst_ptr` inte ligger i modulens minne. Ett anrop som returnerar ett fel kopierar ingenting. Samma anrop ger samma svar var i sidans liv det än görs, också utanför en frame.
- **[SPEC-L.32.3]** Vad läsningen kostar av frame-budgeten (SPEC-5.3.3) är klientens eget mått och inte en del av ABI:t.

### L.33 Handkontroll

Ett spel med två spakar och analoga avtryckare går inte att bära på tangenter. En handkontroll ger
sidan en ny händelse, `PAD`, med hela kontrollens läge i de fyra tal en händelse har. Ingen import och
ingen capability tillkommer: sidan kan inte fråga efter en handkontroll, och får veta att en finns
först när användaren trycker på en av dess knappar. För en sida som inte får någon `PAD` ändras inget i §5,
bilaga A eller bilaga D–L.32.

| Nr | Händelse | a | b | c | d | Från |
| --- | --- | --- | --- | --- | --- | --- |
| 13 | `PAD` | knappar | vänster spak | höger spak | avtryckare | 1.9 |

| Bit i `a` | Knapp | Bit i `a` | Knapp |
| --- | --- | --- | --- |
| 0 | nedre (A, kryss) | 7 | den högra mittknappen (meny, start) |
| 1 | högra (B, cirkel) | 8 | vänster spak intryckt |
| 2 | vänstra (X, fyrkant) | 9 | höger spak intryckt |
| 3 | övre (Y, triangel) | 10 | styrkors upp |
| 4 | vänster axelknapp | 11 | styrkors ned |
| 5 | höger axelknapp | 12 | styrkors vänster |
| 6 | den vänstra mittknappen (visa, välj) | 13 | styrkors höger |

- **[SPEC-L.33.1]** Händelsen `PAD`, nummer 13, är ny i 1.9. `a` är knapparna som är nere, en bit var enligt tabellen, och bit 14 och uppåt är 0. `b` är vänster spak och `c` höger: de lägre 16 bitarna är x och de övre 16 y, var och en ett tal med tecken från −32767 till 32767, positivt åt höger och nedåt, och 0 i vila. `d` är avtryckarna: de lägre 16 bitarna vänster och de övre 16 höger, 0 släppt till 32767 helt intryckt.
- **[SPEC-L.33.2]** `PAD` bär läget, inte en ändring. Innan den första har kontrollen läget 0, 0, 0, 0. Värden levererar högst en `PAD` per frame, omedelbart före nästa `vy_frame` och efter en `POINTER_DELTA` (SPEC-E.2.3), som då står omedelbart före `PAD`, och bara när läget skiljer sig från det sidan senast fick. En ändring ber om en frame som en händelse gör.
- **[SPEC-L.33.3]** Sidan får ingen `PAD` förrän användaren har tryckt ned en av de fjorton knapparna medan sidan visas och fönstret har tangentbordets fokus. En spak eller en avtryckare räcker inte. Undantaget är en kontroll som klienten själv ritar på en pekskärm (SPEC-7.2.10): den är inte ansluten till något och säger inget om datorn, och den första beröringen av den räcker. Vilken kontroll det är, hur många som är anslutna och om någon är det får sidan inte veta. Är flera anslutna är läget den kontrolls vars knapp senast trycktes ned.
- **[SPEC-L.33.4]** När sidan göms, när fönstret förlorar fokus och när kontrollen försvinner blir läget 0, 0, 0, 0, och regeln om den första knappen (SPEC-L.33.3) gäller på nytt. En sida vars manifest säger en ABI före 1.9 får ingen `PAD`.
- **[SPEC-L.33.5]** Ett tryck på en av knapparna är ett tryck för ljudet (SPEC-F.2.5) och inget annat: det låser ingen mus, läser inget urklipp, signerar ingenting och flyttar inget fokus.
- **[SPEC-L.33.6]** Vilka kontroller klienten läser, och hur stor del av en spaks väg närmast mitten som räknas som vila, är klientens egna mått och inte en del av ABI:t. En klient som inte läser några kontroller levererar ingen `PAD`.

### L.34 Målade bilder

`IMAGE` och `SPRITE` tar varje pixel ur en enda källpixel. Det är rätt för pixelkonst och för en bild
som visas i sin egen storlek, men en målad bild blir taggig när den krymps och kantig när den
förstoras, och ett gränssnitt visas i alla storlekar och skalor. `PICTURE` ritar en del av en bild
filtrerad, och lägger en färg över den: en ikon som är grå medan den vilar, eller en tavla som tonas in,
är samma bild. Den kräver ingen capability, och inget i §5 eller bilaga A–L.33 ändras.

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 80 | `dl_picture(x: f32, y: f32, w: f32, h: f32, resource_id: i32, sx: i32, sy: i32, sw: i32, sh: i32, tint: i32) -> i32` | `(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32` | 1.9 |

| Op | Namn | Fält | Byte | Från |
| --- | --- | --- | --- | --- |
| 0x25 | `PICTURE` | x, y, w, h: f32; resource_id: u16; sx, sy, sw, sh: u16; tint: u32 | 31 | 1.9 |

- **[SPEC-L.34.1]** `dl_picture` är ny i 1.9 med signaturen ovan, den åttionde importen i förteckningen: den lägger en `PICTURE` i den öppna listan, kräver ingen capability, läser inget minne och avkodar och cachar bilden som `dl_image` (SPEC-6.5.1). En `PICTURE` står där en `SPRITE` får stå, och hör inte till 3D-delen (SPEC-D.4.2).
- **[SPEC-L.34.2]** Den prövar i den här ordningen och returnerar det första som gäller: `E_DL_STATE` utan öppen lista; `E_DL_FULL` när listan inte har plats för opkoden (SPEC-6.1.6, SPEC-9.3.2); `E_RESOURCE` när `resource_id` inte är en bild i paketet som går att avkoda (som för `dl_sprite`, SPEC-D.2.2); `E_ARG` när källrektangeln `(sx, sy, sw, sh)` inte ligger helt inom bilden, som SPEC-D.2.2 säger det. `tint` är en färg som i SPEC-6.1.5, och varje värde gäller. Ett anrop som returnerar ett fel lägger ingenting i listan.
- **[SPEC-L.34.3]** `PICTURE` är opkod 0x25 med fälten ovan i den ordningen, little-endian, 31 byte med opkoden, och skapas bara av `dl_picture`.
- **[SPEC-L.34.4]** Den som ritar litar inte på listan: en `PICTURE` ritar ingenting, och hämtar ingen pixel ur någon bild, i de fall där en `SPRITE` med samma mål och källa inte gör det (SPEC-D.3.4).

### L.35 Hur målade bilder ritas

Reglerna är heltal från kanterna till den färdiga pixeln, så att processorn och grafikkortet ger samma
byte (SPEC-2.1.5). Filtret är det vanliga triangelfiltret: en bild i sin egen storlek ritas orörd, en som
förstoras blandas rakt mellan sina pixlar, och en som krymps är ett vägt medelvärde av dem den täcker.

- **[SPEC-L.35.1]** Målet är hela pixlar: med kanterna `v` i fysiska pixlar som SPEC-D.3.2 räknar dem är `L`, `R`, `T` och `B` lika med `⌊v + ½⌋`, och `PICTURE` ritar pixlarna `L ≤ px < R`, `T ≤ py < B`, `D = R − L` breda och `B − T` höga. Är något av måtten 0 eller mindre ritas ingenting.
- **[SPEC-L.35.2]** Vågrätt, med `S = sw` och `i = px − L`, har källrektangelns kolumn `j` tyngden `t_j = max(0, r − |(2j + 1)·D − (2i + 1)·S|)`, där `r = 2 · min(max(D, S), 4·D)`: en källpixel vars mitt är fyra källpixlar eller mer från målpixelns mitt väger alltså ingenting, hur mycket bilden än krymps. Med `N = Σ t_j` över `0 ≤ j < S` är vikten `w_j = ⌊t_j · 2^14 / N⌋`, och det som fattas till summan 2^14 läggs på den kolumn som har störst `t_j`, den första av dem när flera är lika. Lodrätt räknas raderna likadant med `sh` och `B − T`.
- **[SPEC-L.35.3]** En källpixel `(R, G, B, A)` räknas som `(R·A, G·A, B·A, 255·A)`. Först vågrätt: varje källrad ger `h = ⌊(Σ w_j · c_j + 2^13) / 2^14⌋` för var och en av de fyra. Sedan lodrätt: `v = ⌊(Σ w_k · h_k + 2^13) / 2^14⌋` över raderna, och pixelns premultiplicerade byte är `⌊(v + 127) / 255⌋`.
- **[SPEC-L.35.4]** Färgen läggs på sist: med `tint` som `(r, g, b, a)` och den filtrerade pixeln `(R, G, B, A)` blir alfa `⌊(A·a + 127) / 255⌋` och varje färg `⌊(R·⌊(r·a + 127) / 255⌋ + 127) / 255⌋`. Pixeln läggs över det som redan är ritat som en `SPRITE`s pixel gör. `0xFFFFFFFF` ändrar ingenting.
- **[SPEC-L.35.5]** En `PICTURE` räknas mot rasteriseringens budget (SPEC-5.3.3) med klientens eget mått, som inte är en del av ABI:t men är detsamma för samma lista i samma fönster.

## Bilaga M: ABI 1.10

Tillägg till ABI 1.9 enligt SPEC-5.3.5, SPEC-D.1.2, SPEC-E.1.2, SPEC-F.1.2, SPEC-G.1.2, SPEC-H.1.2,
SPEC-I.1.2, SPEC-J.1.2, SPEC-K.1.2 och SPEC-L.1.2: nya nummer, inga ändrade. §5, bilaga A och C till L står
orörda och gäller fullt ut i en 1.10-klient; det gäller särskilt bilaga F, vars ljud svarar och låter som
förut. Bilagan gäller ABI:ts minor-version, den som står i manifestets `abi`. Hotanalyser:
`docs/reviews/hotanalys-ljud-i-rymden.md` och `docs/reviews/hotanalys-filer-medan-sidan-kors.md`. Bilagan fryses med den första klient som släpps med
`abi_version()` 110 (SPEC-M.1.2); statusraden överst säger vilken release det är.

### M.1 Version

- **[SPEC-M.1.1]** ABI 1.10 är ABI 1.9 med tilläggen i den här bilagan: en 1.10-klient returnerar 110 från `abi_version()` och ger `abi_minor` 10 till `vy_init`, och ingen signatur, opkod, händelse eller kod ur 1.0 till 1.9 är ändrad eller borttagen. Ingen capability, händelse eller opkod tillkommer.
- **[SPEC-M.1.2]** ABI 1.10 fryses när den första klient som har den släpps. Efter det ändras ingenting i den här bilagan inom 1.x; det som kommer till i en senare minor-version får nya nummer i en bilaga för den versionen.

### M.2 Ljud ur paketet

| Nr | Import | Signatur | Från |
| --- | --- | --- | --- |
| 81 | `snd_open(id: i32) -> i32` | `(i32) -> i32` | 1.10 |

- **[SPEC-M.2.1]** `snd_open(id)` är ny i 1.10 med signaturen ovan, den åttioförsta importen i förteckningen, och kräver ingen capability. Den gör ett ljud av resursen `id`, en QOA-fil som är rådata i paketet (som i SPEC-L.32.1), utan att en byte av den går genom modulen. Ljudet får id och släpps som ett ljud av `snd_sample` (SPEC-F.2.2, SPEC-F.2.3) och räknas bland de 256 levande, men inte mot de 16 MiB: filen räknas redan i paketet. Det spelas i en ljudlista (SPEC-M.3.1); `snd_play` med det ger `E_ARG`.
- **[SPEC-M.2.2]** Den prövar i den här ordningen och returnerar det första som gäller: `E_RESOURCE` när `id` inte är rådata i paketet (som SPEC-L.32.2); `E_ARG` när filen inte har formen i SPEC-M.2.3; `E_QUOTA` när instansen har 256 levande ljud eller redan har fått id 2^31 − 1; annars ljudets id.
- **[SPEC-M.2.3]** Filen är, big-endian: `qoaf`, `samples: u32` som inte är 0, och sedan frames som var och en rymmer 5 120 prover per kanal, den sista det som är kvar. En frame är `channels: u8`, `rate: u24`, antalet prover per kanal `u16`, framens längd i byte `u16`, 16 byte tillstånd per kanal och 8 byte per kanal för varje påbörjat 20-tal prover. `channels` är 1 eller 2 och `rate` 8 000–48 000, lika i alla frames, varje frames antal och längd är just de som `samples` ger, och efter den sista frame:en är filen slut. Vilka byte som helst i resten av filen är ett ljud: avkodningen följer QOA:s specifikation med summor som slår runt i 32 bitar, och varje prov hålls inom 16.

### M.3 Ljudlistan

| Nr | Import | Signatur | Från |
| --- | --- | --- | --- |
| 82 | `snd_scene(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 1.10 |

Vid `ptr` ligger `40 + 64 · count` byte, little-endian: huvudet och sedan rösterna.

| Byte | Huvudets fält | Värden |
| --- | --- | --- |
| 0 | `at[3]: f32` | lyssnarens plats, belopp högst 2^20 |
| 12 | `forward[3]: f32` | dit lyssnaren vänder ansiktet, belopp högst 2^20 |
| 24 | `up[3]: f32` | lyssnarens uppåt, belopp högst 2^20 |
| 36 | `decay: u16` | tiden i ms tills ekot har fallit 60 dB, 0–10 000; 0: inget eko |
| 38 | `damp: u16` | hur mycket fortare ekots diskant faller, 0–1 000 |

| Byte | Röstens fält | Värden |
| --- | --- | --- |
| 0 | `key: u32` | sidans eget nummer på rösten, inte 0 och bara en gång i listan |
| 4 | `sound: u32` | ett levande ljuds id |
| 8 | `after: u32` | 0: rösten börjar nu; annars `key` för den röst den väntar på, inte sin egen |
| 12 | `at: u32` | provet i `after`s ljud där rösten börjar; 0 när `after` är 0 |
| 16 | `from: u32` | det första provet, före ljudets slut |
| 20 | `until: u32` | provet där rösten tar slut, högst ljudets längd; 0: ljudets slut |
| 24 | `loop_from: u32` | slingans första prov |
| 28 | `loop_to: u32` | provet efter slingans sista, högst ljudets längd och minst 64 efter `loop_from`; 0: ingen slinga, och `loop_from` är 0 |
| 32 | `strength: u16` | styrkan i tusendelar, 0–1 000 |
| 34 | `pitch: u16` | takten i tusendelar, 250–4 000 |
| 36 | `muffle: u16` | 0 öppet till 1 000 bakom en tjock vägg |
| 38 | `echo: u16` | hur mycket som går till ekot i tusendelar, 0–1 000 |
| 40 | `priority: u8` | 0–255 |
| 41 | `flags: u8` | bit 0: rösten har en plats; de andra 0 |
| 42 | `u16` | 0 |
| 44 | `x, y, z: f32` | platsen, belopp högst 2^20; utan plats är `x` balansen, −1 vänster till 1 höger, och `y` och `z` 0 |
| 56 | `near: f32` | full styrka inom detta avstånd, 2^−6 till 2^20; utan plats 0 |
| 60 | `far: f32` | tyst från detta avstånd, över `near` och högst 2^20; utan plats 0 |

- **[SPEC-M.3.1]** `snd_scene(ptr, count)` är ny i 1.10 med signaturen ovan, den åttioandra importen i förteckningen, och kräver ingen capability; undantaget från SPEC-2.1.4 är det i SPEC-F.2.1, med samma villkor. Den ersätter instansens ljudlista med den vid `ptr`. Listan är sidans hela ljudläge och gäller tills nästa kommer, också när sidan inte kör: en röst som inte står i den ljuder inte. Den är inte en del av display-listan, och spelningarna i bilaga F räknas för sig.
- **[SPEC-M.3.2]** Den prövar i den här ordningen och returnerar det första som gäller: `E_ARG` när `count` inte är 0–256, när byten inte ligger i modulens minne, när ett fält ligger utanför sina värden ovan eller inte är ett ändligt tal, när `r · r < 2^−20` med `r = up × forward = (u_y f_z − u_z f_y, u_z f_x − u_x f_z, u_x f_y − u_y f_x)` räknat i `f32`, eller när en röst med ett ljud om två kanaler har en plats; `E_GESTURE` enligt SPEC-F.2.5, som för `snd_play`; `E_QUOTA` när sidan redan har fått 0 från åtta `snd_scene` sedan dess senaste `vy_frame` började, eller sedan den laddades; annars 0. Ett anrop som returnerar ett fel ändrar ingenting.
- **[SPEC-M.3.3]** En röst är densamma så länge dess `key` står i varje lista med samma `sound`; med ett annat ljud är det en ny röst. `after`, `at` och `from` läses när rösten är ny, och en ändring av dem senare betyder ingenting. De andra fälten får ändras: ljudet går vidare där det är och glider till det nya. En röst vars `key` inte står i listan tonas ut. En röst som har tagit slut är tyst tills dess `key` har varit borta ur en lista. Allt som ändras i en lista ändras på samma prov, och röster som börjar med samma lista börjar på samma prov.
- **[SPEC-M.3.4]** Med en slinga går rösten från provet före `loop_to` till `loop_from`, varje gång den når dit; en röst som redan är förbi `loop_to` går till slutet. Den tar slut när den når `until`, eller ljudets slut; är `until` lika med `loop_to` tar den slut där i stället för att gå runt. Provräkningen är ljudets egen, i `rate` prover i sekunden vid `pitch` 1 000.
- **[SPEC-M.3.5]** En röst med `after` börjar på det prov där rösten `after` nästa gång når sitt prov `at`, med slingan inräknad, eller där den tar slut om det sker före. Är `at` lika med den röstens `loop_to` är det där den går runt. Den börjar genast när listan inte har någon röst `after`, eller när den rösten redan har tagit slut. En röst som väntar på en röst som själv väntar börjar inte före den, och röster som väntar på varandra i ring börjar aldrig.
- **[SPEC-M.3.6]** Axlarna är 3D-lagrets (SPEC-D.6.1): `up × forward` pekar åt lyssnarens höger. En röst med en plats hörs från platsen, så stark som `strength` inom `near`, svagare med avståndet bortom och tyst från `far`. En röst utan plats hörs lika var lyssnaren än är.
- **[SPEC-M.3.7]** Högst 64 av listans röster hörs samtidigt: de med högst `priority`, och bland lika de som är starkast hos lyssnaren. De andra går vidare ohörda och hörs när de får plats. En sida hörs som SPEC-F.2.6 och SPEC-F.2.8 säger, men listan bryts inte när sidan tystnar: den går vidare ohörd efter klientens klocka, och det som då ljuder hörs när sidan hörs igen. Listan är borta när sidan lämnas, laddas om eller stannar. `snd_drop` på ett ljud som listan har tonar ut dess röster, som då är borta.
- **[SPEC-M.3.8]** Hur en plats, en vägg och ett eko blir ljud är klientens eget mått (SPEC-11.3.15), som SPEC-F.2.7 säger, och svaren beror bara på det som SPEC-F.2.7 säger. Ingen import berättar vilka röster som hörs, hur långt de har kommit eller om användaren har hörlurar.
- **[SPEC-M.3.9]** Den process som har fönstret prövar ljuden och listorna igen, som SPEC-F.2.9. Den har själv filerna ur paketet och får av flikprocessen bara veta vilken resurs som öppnas, tar inte emot en lista som bryter mot fältens värden eller som kommer utan ett tryck som den själv har lämnat, och låter en röst vara tyst när dess ljud inte finns eller dess prover inte ryms i det.

### M.4 Filer som kommer medan sidan körs

En sida får bära mycket (SPEC-4.1.5), och det mesta av det behövs inte för att den ska kunna börja: en
bana som ingen har gått in i, en figur längre fram. Med `later` i manifestet säger sidan vilka resurser
den klarar sig utan i början, och med `res_ready` frågar den om de har kommit.

| Nr | Import | Signatur | Från |
| --- | --- | --- | --- |
| 83 | `res_ready(id: i32) -> i32` | `(i32) -> i32` | 1.10 |

- **[SPEC-M.4.1]** `res_ready(id)` är ny i 1.10 med signaturen ovan, den åttiotredje importen i förteckningen, och kräver ingen capability. Den returnerar 1 när resursen `id` (SPEC-4.5.1) är här, 0 när den är på väg och `E_RESOURCE` när `id` inte är en resurs i paketet (0 är modulen själv). Bara en resurs från manifestets `later` och framåt (SPEC-8.1.2) kan vara på väg; de andra är här innan `vy_init` anropas. En resurs som har kommit är här så länge sidan lever.
- **[SPEC-M.4.2]** Medan en resurs är på väg svarar varje import som läser eller ritar den `E_RESOURCE` och ändrar ingenting; när den är här svarar de som om den alltid hade varit det. Det är det enda undantaget från SPEC-L.32.2:s sista mening. En import som bara säger hur en resurs ska ritas (`dl_rim`, `dl_cut`, `dl_sheer`, `dl_wind`, och `dl_matter` för sin `image`) får nämna den redan innan. Ingen händelse säger att en resurs har kommit: sidan frågar igen i en senare frame.
- **[SPEC-M.4.3]** Klienten hämtar resurserna från `later` och framåt i manifestets ordning, hur sidan än frågar, så att det en sida gör inte syns i vad som hämtas annat än att hämtningen slutar när sidan gör det: när den stängs, stannar eller stoppas. En sida som får nå origin den kom ifrån med `net` kan redan säga det dit, och för den får klienten hämta det sidan har frågat efter först. En klient får ha hämtat allt innan sidan startar, och har det när sidan kom som ett helt paket (SPEC-7.2.1).
- **[SPEC-M.4.4]** En resurs är här först när hela filen är det manifestet säger: dess SHA-256, dess storlek och, för en bild, dess mått (SPEC-7.3.1, SPEC-8.1.2). En fil som inte kommer, eller är något annat, är på väg tills klienten har fått den rätta; en fil med rätt SHA-256 vars storlek eller mått inte är de manifestet säger är på väg för alltid och hämtas inte igen (SPEC-7.3.1); sidan får aldrig veta varför den dröjer.
