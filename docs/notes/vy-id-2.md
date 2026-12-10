# Vy-ID steg 2, första halvan: en sida får fråga vem användaren är

Gren `vyid2`. Fortsättning på `vyid1` (`docs/notes/vy-id-1.md`). Ägarens beställning: identifiera
sig en gång och sedan vara identifierad mot alla Vy-sidor, med en säker pipa till sidans backend.
Tanken står i `docs/identitet/README.md` och hoten i `docs/reviews/hotanalys-identitet-2.md`.

Det här är den halva som inte har något fönster (CLAUDE.md: headless först). Bilaga G är **under
arbete**. Ingen klient släpps med den förrän ägaren säger ja till att frysa.

## Vad som ändrades

- **SPEC:** ny bilaga G (ABI 1.4), SPEC-8.2.5 (capabilityn `identity`), statusraden säger
  "ABI 1.4 under arbete (bilaga G)", och SPEC-7.4.7 nämner att en sida med obekräftad utgivare kan
  frågas om `identity` på samma villkor som `net` (SPEC-G.2.7). Inget fryst är rört.
- **`vy-abi`:** `ABI_MINOR` 4; import 42 `id_sign`; event 21 `ID_SIGNED`; capability 7 `identity`;
  gränserna i `vy_abi::id`. Tabellerna för 1.0–1.3 är orörda, och deras listningar har kvar sina
  kontrollsummor.
- **`vy-runtime`:** `id_sign` prövar i ordningen i SPEC-G.2.2 och lämnar frågan vidare
  (`take_id_requests`); svaret kommer från värden (`id_signed`) och läggs i modulens minne genom
  `vy_alloc`. Körmiljön har ingen nyckel. Vad sidan får fråga är `IdGrant`: `Off`, `Ask` eller `On`.
- **`vy-manifest`:** `identity` {} i `capabilities`, bara med `abi` 1.4 eller senare
  (`Problem::CapabilityTooNew`), alltid en fråga i policyn, aldrig automatisk.
- **`vy-sdk`:** `id::sign`, `Event::IdSigned`, `Capability::Identity`, `id::said` (läser vad ett
  intyg säger utan att pröva det) och teststöd i `mock`.
- **`vy-id`:** `Identity::from_parts` och `Identity::told`, för en klient som får veta vem den är.
- **`vy-cli`:** `abi-dump 1.4`; den huvudlösa klienten svarar på `id_sign` med den identitet ett
  fall anger (`identity = {…}` i `cases.toml`).
- **`vy-shell`:** ger aldrig `identity` vid laddning och frågar inte om den då. Mer än så gör
  klienten med fönster inte: den svarar nej på `id_sign`.
- **`modules/intyg`:** referenssida 14, med sex konformansfall.

## Beslut

- **En import, inte flera.** Sidan kan bara be om ett intyg över en fråga. Inget "vem är
  inloggad?", inget "logga ut", ingen lista över konton: det hör till klientens egen yta
  (princip 3), och varje sådan import hade varit en ny sak att läcka genom.
- **Frågan ställs vid första begäran, inte vid laddning.** En sida som aldrig ber om ett intyg ska
  aldrig ge användaren en fråga. Därför är `identity` inte bland det skalet löser vid laddning, och
  körmiljön har tre lägen i stället för sant eller falskt.
- **Ett tryck krävs bara när klienten skulle behöva fråga.** Efter ett ja kan sidan be om ett nytt
  intyg utan tryck (servern vill ha en ny fråga besvarad vid varje anslutning). Före ett ja, eller
  när ingen är inloggad, krävs ett tryck, så att en fråga aldrig dyker upp av sig själv.
- **Svaret är asynkront.** Fönstrets process kan behöva fråga användaren eller förnya ett
  certifikat över nätet. En import som väntade på det hade låst sidan.
- **Samma kod för "nej" och "ingen identitet".** En sida ska inte kunna se om användaren har ett
  Vy-ID innan användaren sagt ja. Det som ändå går att se efteråt står i hotanalysen, punkt 8.
- **`E_OOM` lades till bland svaren** när det visade sig att en sida kan sakna plats för intyget:
  alternativet var att begäran aldrig fick något svar.
- **`id::said` finns, och heter så.** En sida vill visa ett namn medan servern svarar. Att läsa
  intyget i varje sida för sig hade gett tjugo halvbra läsare. Den prövar ingenting, och det står
  i namnet, i dokumentationen och på referenssidans skärm.
- **Ett fall är sin egen ID-tjänst.** Nycklarna står i klartext i fallet. Då är samma fall samma
  intyg, byte för byte, och inget i sviten behöver ett nät.

## Mätt

- Varje sida betalar för den nya händelsen, också den som aldrig frågar: `hello` 6 534 → 6 593 byte
  (+59), `form` 32 709 → 32 924 (+215), `widgets` 57 924 → 58 167 (+243). Första försöket kostade
  +361 i `form`; avkodningen går nu genom samma funktion som varje imports statuskod. `form` har
  376 byte kvar till sitt tak (33 300).
- `intyg.wasm` var 22 515 byte när halvan granskades (noteringen sade först 22 689, vilket var fel), och är 22 674 efter rättningarna.
- Formatet i SPEC-G.2.4 stämde med koden från steg 1 vid första körningen
  (`spec_g_2_4_an_assertion_is_these_bytes` bygger intyget för hand ur meningen).

## Inte gjort, inte prövat

- **Klienten med fönster.** Frågan, inloggningen, var nyckeln ligger, att ta tillbaka ett ja,
  utloggning, förnyelse av certifikat. Hotanalysen har listan sist. Det är nästa steg, och det
  ska in innan bilagan fryses.
- **En server som prövar ett intyg från en sida.** `verify_assertion` finns sedan steg 1, men
  varken `vy-serve` eller rummen använder den. Arena vet alltså inte vem en spelare är än.
- **Tid.** Den huvudlösa klienten prövar inte om ett certifikat har gått ut och ger aldrig `E_NET`.
- **Prestanda.** Ingen mätning mot SPEC §13 är gjord för den här grenen. `id_sign` ligger inte i
  någon väg som en frame går.
