# PR #28 – Frysningen av ABI 1.4 (bilaga G, identitet)

Granskad: `origin/main..0528995`, tre commits: statusraden (`spec:`), frysningen (listningen,
`SPEC-fryst.txt`, testerna, sajten, dokumenten) och `vy-cli render --grant identity`. Under
granskningen kom en fjärde, `ebd091b`, som bara rör ett test i vy-proto (en port som är fri för
både UDP och TCP); den har jag läst och inget mer. Jag skrev inte koden och har inte ändrat i den.
Mina tester ligger i `crates/vy-cli/src/review_0076.rs` (två rader i `lib.rs` tar in den): tre
stycken, två gröna och ett rött som är ignorerat.

**Dom.** Frys efter fynd 1 och 2, och slå inte ihop före fynd 3. En frysning går inte att ta
tillbaka, och de två första fynden är fel i bilagans text som bara kan rättas nu. Båda är några
ord:

- **Bör före frysningen:** meningen om vad ett tryck är säger två saker om Tab medan musen är låst
  (fynd 1).
- **Bör före frysningen:** ett konformansfall kan inte ange certifikatets nivå, men intyget och
  Intyg beror på den (fynd 2).
- **Bör före merge:** sajten byggs från `main` och får Intyg innan någon klient med 1.4 är släppt,
  och en 0.6-klient visar då inte ens sidans reserv (fynd 3).
- **Liten, bilagans text:** två formuleringar går att läsa på två sätt (fynd 4). Tas i samma
  `spec:`-commit som 1 och 2. **Liten, text utanför bilagan:** fynd 5.

Resten håller: intygets och certifikatets form stämmer byte för byte med `vy-id`, ordningen i
SPEC-G.2.2 med körmiljön, kontrollsummorna räknar jag fram likadant, ingen gammal rad i
`SPEC-fryst.txt` är ändrad, och listningen är låst till rätt SHA-256. Intyg byggs och ritas som
serverns avbild gör det.

**Vad ändrades.** Statusraden säger att ABI 1.4 är fryst sedan v0.7.0. Bilaga G låses av
`SPEC-fryst.txt` och listningen `docs/ABI-1.4.md` av sin SHA-256, sajten publicerar sidor för 1.4,
och `vy-cli render` tar `--grant identity` så att förhandsbilden av Intyg går att rita.

**Spec-id som berörs.** SPEC-G.1.1–G.2.8 fryses. Ingen normativ mening ändras.

**Risk.** Fynd 1 och 2 kan bara rättas före frysningen. Efter den står texten kvar så för alltid,
och en annan klient kan följa den och ändå falla i sviten. Fynd 3 syns för var och en med en
släppt klient som öppnar Intyg på den publika sajten.

**Bevis.**

- Gröna på grenen: `abi_doc` (11 tester, bland dem `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`,
  `spec_g_1_2_abi_1_4_listing_is_frozen` och `an_abi_under_work_is_not_released`), `spec_g`-testerna
  i vy-cli (12), `tests/release.rs` (8), vy-abi (38) och vy-dev. `spec_trace.py`: 218 av 218.
  `cargo fmt --check` och `clippy -p vy-cli --tests -D warnings` är rena.
- Ingen kod i vy-runtime, vy-render eller vy-dl är ändrad, så prestandagrinden berörs inte.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad mot `hotanalys-identitet-2.md`.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Bilagan mot koden | Intyget och certifikatet stämmer fält för fält med `vy_id` (`Cert::body`, `assert_message`, `assertion`): magiska byte, längder, taggarna med nollbyte, little-endian, SHA-256 av det signerade certifikatet. Ordningen i G.2.2 är körmiljöns, och 1 024 byte, 30 i minuten och 1 s stämmer. Ett svar lämnas före `vy_event`, så en ny begäran från hanteraren går (G.2.3, G.2.8). Fönstrets process prövar själv tryck, flik, fokus och fråga (G.2.5) och räknar till 30. Avvikelser: fynd 1, 2 och 4. |
| Hänvisningar ut ur bilagan | Bilagan hänvisar till åtta meningar som inte fryses: SPEC-7.4.3, 7.4.7, 8.2.5, 9.2.1, 9.5.1, 9.6.1, 10.3.1 och 11.3.8. Testet ser till att de finns, men inte att de handlar om samma sak. Noten och CLAUDE.md nämner bara 11.3.8 (fynd 5). |
| `SPEC-fryst.txt` | Mitt eget skript räknar fram samma tolv värden för bilaga G. Diffen lägger bara till rader. Nycklarna är 106 (94 + 12). |
| Listningen | Filen har SHA-256 `80b30f30…b8897e`, som testet kräver, och testet jämför den också med `vy-abi`. |
| `an_abi_under_work_is_not_released` | `FROZEN_MINOR` är 4. En build med `ABI_MINOR` 5 fäller testet tills statusraden säger "under arbete (bilaga". |
| `publish_site.sh` och dess tester | 1.4 räknas som släppt. Sajten får 26 sidor, Intyg med. `VY_SITE_AHEAD=intyg` vägras nu, eftersom ingen sida ligger före. |
| Serverns avbild | Docker har jag inte kunnat köra. Jag körde i stället avbildens två steg för Intyg: `vy-publish build` och `vy-cli render … --grant identity`. Båda går igenom, och förhandsbilden visar sidan utan någon som svarar ja. På `main` vägrar `render` namnet `identity`, så commit 3 behövs. |
| `release.yml` | Statusraden saknar "under arbete (bilaga", så jobbet `version` släpper igenom. Taggen ska vara arbetsytans version, och den är 0.6.1. v0.7.0 kräver alltså först commiten som sätter 0.7.0, som `release: v0.6.0` gjorde. |

## Fynd

**1 (bör före frysningen). Tab under muslåset är och är inte ett tryck.** SPEC-G.2.2 säger: "Ett
tryck är här ett `POINTER_DOWN` eller ett `KEY_DOWN` som inte är en upprepning, levererat till
instansen som den händelsen: Tab, som värden konsumerar (SPEC-10.3.1), är inget tryck."

- Medan musen är låst konsumerar värden inte Tab. Sidan får den som `KEY_DOWN` (SPEC-E.2.6).
  Enligt meningens första halva är den då ett tryck. Enligt den andra är den det inte.
- Koden säger nej i båda processerna (`Runtime::event_locked`, `Shell::send_page_event`).
  Hotanalysen ville utesluta "en Tab som sidan aldrig får", och den här får sidan.
- Följden är liten, men en annan klient kan läsa meningen åt andra hållet, och ett fall i sviten
  kan skrivas åt vilket håll som helst.
- Rättning som håller koden: "Tab är aldrig ett tryck, inte heller när sidan får den medan musen
  är låst (SPEC-E.2.6)."
- Grönt test som visar läget: `review_0076_a_tab_under_the_lock_reaches_the_page_and_is_no_press`.

**2 (bör före frysningen). Nivån saknas i det ett fall kan ange.** SPEC-G.2.8 räknar upp vad ett
fall anger om identiteten ("kontots namn och nummer, identitetens nyckel, certifikatets tider,
tjänstens värd och nyckel") och lovar att samma fall ger samma intyg, byte för byte.

- Certifikatet i varje intyg har också en nivå (SPEC-G.2.4). Den nämns inte, och fallens format
  i `cases.toml` har inget ord för den. `vy-cli` sätter 1 (`CaseIdentity::persona`).
- Intyg visar nivån. Guldträdet för `intyg-800x600@1-ja` har "Styrkt med: namn och lösenord". En
  klient som följer bilagan men väljer en annan nivå får andra byte och faller i sviten.
- Rättning: lägg "certifikatets nivå (1 om fallet inte anger någon)" i uppräkningen, och `level`
  i fallens format.
- Grönt test som visar läget: `review_0076_the_level_is_in_the_assertion_and_no_case_says_it`
  (behöver `target/wasm/intyg.wasm`).

**Hur 1 och 2 rättas utan att ändra en fryst rad.** Raderna för bilaga G i `SPEC-fryst.txt` har
ännu aldrig stått på `main`. Gör om grenen: rättelsen blir ett `spec:`-commit före
`spec: ABI 1.4 är fryst`, och frysningens commit räknar om raderna för G. Efter merge går det inte.

**3 (bör före merge). Sajten får Intyg före releasen.** Railway bygger serverns avbild från
varje push till `main` (`ci.yml`, jobbet `server`), och avbilden publicerar varje sida vars ABI
`publish_site.sh` räknar som släppt.

- Grenen räknar 1.4 som släppt "since v0.7.0", men arbetsytan är 0.6.1 och ingen klient med 1.4
  är ute. CLAUDE.md säger att sajten bara visar sidor för släppta ABI-versioner.
- En 0.6-klient kan inte läsa Intygs manifest. `identity` är en capability den inte känner, så
  den svarar `unknown field "capabilities.identity" (SPEC-8.1.2)` och visar ingen reserv
  (SPEC-4.3.3, och v0.6.1:s eget test "a newer manifest with an unknown capability").
- Med 1.3 kom frysningen och `release: v0.6.0` i samma PR, så det fanns inget glapp.
- Rättning: be ägaren om ja till v0.7.0 och lägg release-commiten på grenen, som för 1.3. Eller
  låt `released` vara utan 1.4 tills den commiten kommer. Commit 3 kan stå kvar.
- Rött test: `review_0076_the_site_holds_only_what_a_release_in_this_tree_has`. Det blir grönt
  när arbetsytan har den version som statusraden säger.

**4 (liten, bilagans text). Två meningar med två läsningar.**

- SPEC-G.2.6: "Varje öppen sida med samma origin får `CAPABILITY` … och visar det." Som det står
  är det sidan som visar. Det som menas är märket i klientens yta. Skriv "och klienten visar det
  för var och en".
- SPEC-G.2.5: fönstrets process "svarar så på den som går över 30 på en minut (SPEC-G.2.2)".
  G.2.2 ger `E_RATE` som returvärde, men koden svarar med `ID_SIGNED` och `E_DENIED`, som G.2.3
  räknar upp. Skriv "svarar `E_DENIED` på den".

**5 (liten, text utanför bilagan).** Inget test.

- `docs/SDK.md` (ny mening): "en äldre klient visar sidans reserv i stället (SPEC-4.3.3)". Det
  gäller inte en sida som begär `identity` (se fynd 3), och det gör varje sida som använder
  `id_sign`.
- `docs/notes/frysning-1.4.md` och CLAUDE.md säger att bilagan hänvisar till SPEC-11.3.8. Den
  hänvisar till åtta meningar (se tabellen). Viktigast är SPEC-7.4.7 och 8.2.5, där G.2.7 och G.2.1
  hämtar sin mening. Räkna upp alla, som noten för 1.1 gör.
- `docs/RELEASING.md` och huvudet i `release.yml` säger "tjugofem paket". Testet kräver nu 26.

**Smått.**

- Origin har sin längd i en byte (SPEC-G.2.4). En värd på 251 tecken eller fler, som DNS
  tillåter, ger en origin över 255 byte. Då svarar klienten `E_DENIED`, ett skäl som G.2.3 inte
  nämner. Det är inte värt en rättelse.
- "tjänstens värd" i certifikatet är i praktiken värd och port när porten inte är 443 (CI:s tjänst
  signerar som `localhost:8099`). För origin säger texten "värd och port". En server läser fältet
  som en sträng, så inget går sönder.
- `--grant identity` beviljar ingenting. Det säger bara att manifestet begär den och att ingen
  svarar ja. Det står i commiten och i `FileRender::identity`.

## Vad jag inte kunde pröva

`docker build` och CI. Tab under låset i ett riktigt fönster (jag har prövat körmiljön och läst
skalet). En v0.6.1-klient mot Intyg (jag har läst dess kod och dess test).

## Mina tester

| Test | |
| --- | --- |
| `review_0076_a_tab_under_the_lock_reaches_the_page_and_is_no_press` | grön, fynd 1 |
| `review_0076_the_level_is_in_the_assertion_and_no_case_says_it` | grön, fynd 2 |
| `review_0076_the_site_holds_only_what_a_release_in_this_tree_has` | röd, ignorerad, fynd 3 |

**Rekommendation.** Merge efter fynd 1–3. Rätta 1, 2 och 4 i ett `spec:`-commit före frysningen,
och räkna om raderna för bilaga G. Slå ihop med release-commiten för v0.7.0, eller låt sajten vänta
på den. Fynd 5 är några ord och kan tas samtidigt.
