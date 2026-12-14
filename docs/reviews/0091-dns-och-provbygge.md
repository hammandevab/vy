# PR #46 – Vy: frågan efter ett misslyckat DNS-uppslag, och provbygget publikt

Granskad: `4616b77..0ff4e36`, två commits. Jag skrev inte koden och har inte ändrat i den. Mina
tester ligger i `crates/vy-proto/src/review_0091.rs` (fyra; en rad i `lib.rs` tar in dem) och
`crates/vy-cli/tests/review_0091.rs` (fem). Fyra är gröna och fem ignorerade: de visar fynd 1, 3,
4, 6 och 7.

**Dom.** Slå inte ihop förrän fynd 1 är beslutat och rättat; det är några rader åt vilket håll
ägaren än väljer. Läs fynd 2 innan du bestämmer: grenens hotanalys säger att ändringen inte ger en
angripare något nytt, och det stämmer inte helt. Resten håller. Arena får frågan om sin server
också när uppslaget misslyckas, bara vid första besöket, bara för sin egen `https://`-origin, och
inget pinnas. En origin med pinnad nyckel berörs inte. Svaret sparas för origin och hela nyckeln
som förut. Hela vägen från hämtningen till en begäran mot servern fungerar med ett uppslag som
misslyckas. Bara jobbet `publicera` får skriva, bara main publicerar, och en nyckel i mappen
stoppar jobbet innan något läggs ut.

- **Måste före merge:** ett misslyckat uppslag ger också frågan om vem användaren är (`identity`),
  inte bara om servern. Hotanalysen säger "bara om `net`" (fynd 1).
- **Ägarens beslut:** en sajt som har lagt sin DNS-post skyddas inte längre för de användare vars
  uppslag misslyckas. Hotanalysens skäl att det är ofarligt håller bara för oskyddad DNS (fynd 2).
- **Liten:** en ny push kan avbryta publiceringen mellan "ta bort" och "skapa", och då finns
  ingen zip förrän nästa bygge är klart (3). Taggen `provbygge` flyttas vid varje bygge, och då
  fallerar `git fetch --tags` i en klon som har den gamla (4). Grenens test läser arbetsflödets
  text; tre fel jag planterade gick igenom (5). Det vännerna läser har fel om ABI och saknar
  "packa upp" (6). Gammal text säger fortfarande att ett misslyckat uppslag inte ger någon fråga
  (7).

**Vad ändrades.** SPEC-7.4.7 gäller nu också när uppslaget av `_vy.<värd>` misslyckas, inte bara
när posten saknas, och `vy-proto` behandlar `DnsFailed` som `DnsNoRecord`. Klienten skriver hela
skälet till begränsat läge i sin logg, en gång per laddning. Provbygget för Windows byggs vid
varje push till main. Från main läggs det ut som förhandsversionen `provbygge` på release-sidan,
med zip-filen `Vy-Windows-provbygge.zip`. Hotanalysen, RELEASING.md och Instruktioner.txt har
fått nya stycken.

**Spec-id som berörs.** SPEC-7.4.7 (ändrad). SPEC-7.4.3 och SPEC-7.4.5 stämmer med den.
SPEC-G.2.7 (fryst) hänvisar till 7.4.7 och följer därför med (fynd 1). SPEC-7.4.4 och SPEC-7.6.2
gäller som förut.

**Risk.** För Arena är risken liten: på en dator där uppslaget misslyckas kommer nu frågan. Jag har
inte prövat på Windows, och ingen vet än vilket fel ägarens dator får. För säkerheten: en sida kan
nu få `net`, och med ABI 1.4 också `identity`, i fler fall än förut (fynd 1 och 2). För
provbygget: en länk som ibland ger 404, och små besvär med taggen.

**Bevis.**

- **Tester:** `vy-proto` ger 40 gröna och 1 ignorerat, mina inräknade. `vy-shell` ger 151 gröna och
  2 ignorerade i biblioteket, och dess övriga tester är gröna. Till dem byggde jag de 14
  wasm-moduler testerna läser. `vy-manifest` ger 32 gröna. `vy-cli --test release` ger 9 gröna,
  och `--test review_0091` 1 grönt och 4 ignorerade. fmt är ren, och clippy (`-p vy-proto
  -p vy-shell -p vy-cli --all-targets -D warnings`) likaså. `spec_trace.py` spårar 249 av 249 id.
- **Planterade fel:** när jag tog bort grenens ändring i `fetch.rs` föll grenens test och två av
  mina. När jag lade `DnsMismatch` till de fall som ger frågan föll de också. När zip-filen gjordes
  före nyckelsökningen föll grenens arbetsflödestest. Tre andra fel gick igenom det (fynd 5).
- **Hela vägen i fönstrets modell:** jag ändrade tillfälligt `spec_7_4_7_from_the_fetch_to_a_request`
  så att uppslaget ger SERVFAIL, och ändrade sedan tillbaka. Testet var grönt: frågan kom, en
  begäran nekades före ja och gick fram efter. Loggraden blev `vy-shell: vy://open.example:<port>/
  in restricted mode: TXT lookup of _vy.open.example failed: DNS resolver answered with rcode 2; the
  publisher is not confirmed, and net may be asked for`.
- **Arbetsflödet:** jag körde jobbet `publicera`, med ett eget `gh` som bara skriver ner vad det
  ombeds göra. Det gjorde tre anrop: ladda ner, ta bort `provbygge` och skapa den igen vid commiten.
  Texten till releasen fick commit och datum, och zip-filen har `Vy/` överst. En `.key`-fil eller
  mappen `vy-id-konton` stoppade jobbet innan någon release rördes. Det testet är grönt.
- **Taggen:** jag provade git 2.43 i en lokal klon. När taggen hade flyttats gav `git fetch --tags`
  och `git pull --tags` `! [rejected] provbygge -> provbygge (would clobber existing tag)` och
  avslutade med 1. `git describe --tags` gav `provbygge`.

**Nya beroenden.** Inga.

**Hotbild.** Den ändras. En sajt utan DNS-post fick redan frågan, och för den är allt som förut.
Det gäller också Railway-adressen. En origin med pinnad nyckel berörs inte. Men en sajt som har
lagt sin DNS-post är nu bara skyddad för de användare vars uppslag fungerar. Den som tagit över
sajtens webbserver kan få användare vars uppslag misslyckas att svara på frågan om `net`. Med ett
Vy-ID gäller det också frågan om `identity` (fynd 1 och 2). Provbygget är en ny väg ut: den som kan
pusha till main lägger nu ett osignerat program där vänner hämtar det utan att logga in. Förut
låg det bakom en inloggning på GitHub. Det är ägarens ja, och ingen nyckel följer med.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Ger ett misslyckat uppslag mer än ett förfalskat tomt svar? | Ja, i två fall. Det ena är skyddad DNS: där kan en angripare få uppslaget att misslyckas men inte förfalska svaret. Det andra är när uppslaget misslyckas av sig självt. Se fynd 2 (`…_a_server_taken_over_behind_a_record_…`). |
| Vilka `DnsError` ska fortfarande stänga? | Inget, som jag ser det. `BadName` betyder att namnet inte går att fråga efter, till exempel när värden är en IPv6-adress. Där kan ingen lägga en post, och en IPv4-adress ger redan "ingen post" och frågan. `Malformed` kommer bara från användarens egen namnserver, över TCP. SERVFAIL är vad en namnserver som prövar DNSSEC svarar på en förfalskning, men också vad en trasig router svarar, och klienten kan inte skilja dem åt. Att dela upp efter feltyp hjälper alltså inte; beslutet är fynd 2. Alla nio sorterna ger frågan under hela nyckeln (`…_each_failure_asks_under_the_whole_key_…`). |
| Första besöket och pinnad origin | Som förut. Bara grenen för första besöket frågar DNS, och en pinnad origin med en okänd nyckel ger `UnknownKey`, ingen fråga och inget nytt uppslag (`…_a_pinned_origin_is_not_asked_…`). |
| Svaret för origin och hela nyckeln | Som förut: `unconfirmed_scope(origin, key)` i fönstret, och nyckeln är hela nyckeln. Svarar DNS senare att en annan nyckel gäller, finns inget att fråga om, och ett ja från när uppslaget misslyckades gäller inte där. |
| Andra vägar | Rotationen frågar inte DNS. En nyckellogg som inte listar nyckeln ger ingen fråga, inte heller efter ett misslyckat uppslag. `discover_keys` är orörd. Fönstret ser bara på om sidan har en obekräftad nyckel och inte på skälet. Policyn ger `identity` en fråga för varje sådan sida (fynd 1). |
| Loggraden | Den skrivs en gång per laddning i fönstrets laddare, inte vid kontrollerna för omladdning. Den innehåller adressen och skälet: namnet som slogs upp, felet och nyckel-id. Inget hemligt följer med. Adressen till varje sida i begränsat läge hamnar då i loggfilen som vänner ombeds skicka. Det tycker jag är rimligt. |
| SPEC | Meningen stämmer med SPEC-7.4.3 och SPEC-7.4.5. SPEC-G.2.7 följer med (fynd 1). |
| Rättigheter, `if:` och `workflow_dispatch` | Bara `publicera` skriver (`contents: write`), och den läser körningens artefakter (`actions: read`). Den checkar inte ut koden och kör ingen kod ur repot. Bygget har `contents: read`. Körs arbetsflödet för hand från en annan gren hoppas `publicera` över. |
| Texten i heredoc | Rätt. `EOF` står i kolumn 0 när YAML har tagit bort indraget, och bara `$short` och `$day` byts ut. |
| Ta bort och skapa igen | Under uppladdningen svarar länken 404, och vid en avbruten körning längre (fynd 3 och 4). |
| Nycklar i zip-filen | Bygget gör bara två nycklar, `prov.key` i `RUNNER_TEMP` och ID-tjänstens `issuer.key`. Båda tas bort, och mappen söks igenom två gånger. Klientens profil (beslut, Vy-ID) ligger i `%APPDATA%\vy` och inte i mappen. Sökningen går på filnamn och skiljer på stora och små bokstäver, så `dev.KEY` skulle gå igenom, men ingen sådan fil görs. |
| `v*` och `release.yml` | Det går inte att skriva över en riktig release eller tagg: namnet är fast, `release.yml` körs bara för taggar `v*`, och en tagg som `GITHUB_TOKEN` gör startar inga arbetsflöden. Spärren i `release.yml` förbigås inte i sig, men i sak ligger nu en klient med ABI 1.6, som är under arbete, publikt på release-sidan. Det är ägarens ja. CLAUDE.md:s mening "Ingen klient släpps före det" nämner inte undantaget; RELEASING.md gör det. |
| Varje push till main | Repot är publikt, så minuterna på Windows kostar inget. En dag med många pushar avbryter dock bygget gång på gång, och provbygget byts då sällan. Ett filter på sökvägar behövs inte. |

## Fynd

**1 (måste före merge). Ett misslyckat uppslag ger också frågan om vem användaren är.**

- SPEC-G.2.7, som är fryst, ger `identity` till "en sida som SPEC-7.4.7 gäller". När 7.4.7 nu
  också gäller ett misslyckat uppslag följer identiteten med. Arena från en sådan dator frågar
  alltså både om servern och, med ett Vy-ID, om vem spelaren är.
- Grenens hotanalys säger "bara om `net`" och tar aldrig upp identiteten. Hotanalysen för
  identitet (`hotanalys-identitet-2.md`, punkt 10) kallar DNS-posten det som hindrar den som tagit
  över en webbserver från att få intyg som sajtens egen server godtar. Där står att det är
  "skälet för en sajt att lägga in sin DNS-post". För en användare vars uppslag misslyckas gäller
  det inte längre.
- Ändringen vidgar alltså undantaget i en fryst bilaga genom en mening utanför bilagan. Enligt
  CLAUDE.md ska den meningen "handla om samma sak".
- Rättning, ett av två sätt. (a) Ett misslyckat uppslag ger bara frågan om `net`, i en egen
  mening (SPEC-7.4.8), så att G.2.7 betyder det den betydde. Arena når sin server, men
  inställningarna följer inte kontot på en sådan dator. (b) Ägaren säger ja också till
  identiteten, och båda hotanalyserna säger det.
- Test: `review_0091_a_failed_lookup_asks_about_net_and_not_who_the_user_is`, ignorerat. Det
  prövar sätt (a).

**2 (ägarens beslut). En DNS-post skyddar inte längre den vars uppslag misslyckas.**

- Hotanalysen säger att den som kan få uppslaget att misslyckas lika gärna kan förfalska ett svar
  utan post. Det stämmer bara för DNS som saknar skydd. En namnserver som prövar DNSSEC svarar
  SERVFAIL på ett förfalskat svar. DNS över TLS eller HTTPS går att blockera men inte förfalska.
  Där kan en angripare få fram ett misslyckat uppslag men inte ett tomt svar. Oftast behövs ingen
  angripare alls: uppslaget misslyckas av sig självt, som på ägarens nya dator.
- Följden: om en sajt har lagt sin DNS-post och någon tar över dess webbserver, frågar klienten
  nu varje användare vars uppslag misslyckas om sidan får nå servern. Frågan säger att utgivaren
  inte är bekräftad. Förut fick de användarna begränsat läge och ingen fråga. Den som har ett
  fungerande uppslag eller en pinnad nyckel märker ingen skillnad.
- Vad som orsakade felet på ägarens dator vet ingen än; loggraden är till för att ta reda på det.
  Om det är Windows sätt att säga "ingen post", alltså en felkod som `dns.rs` inte känner igen,
  hör rättningen hemma där, och SPEC-7.4.7 kan stå kvar som den var.
- Beslutet är ägarens. Han kan behålla ändringen: Arena fungerar då på fler datorer, och
  DNS-posten skyddar bara dem vars uppslag fungerar. Eller så väntar han på loggen. Hotanalysens
  argument behöver skrivas om i båda fallen.
- Test, grönt, som visar läget:
  `review_0091_a_server_taken_over_behind_a_record_is_asked_about_when_the_lookup_fails`.

**3 (liten). En ny push kan avbryta publiceringen mitt i.**

- Hela arbetsflödets `concurrency` avbryter en körning när en ny push kommer, och då avbryts
  `publicera` också. Jobbets egen grupp kan inte hindra det. Kommer avbrottet mellan `gh release
  delete` och `gh release create`, svarar länken 404 tills nästa bygge av main är klart.
- Rättning: lägg avbrottet på jobbet `prov` och inte på hela arbetsflödet.
- Test: `review_0091_a_newer_push_does_not_cancel_a_publication_half_done`, ignorerat.

**4 (liten). Förhandsversionen och taggen tas bort och görs om vid varje bygge.**

- Taggen `provbygge` flyttas därför vid varje bygge. I en klon som har hämtat den förut fallerar
  `git fetch --tags` och `git pull --tags` med "would clobber existing tag", och vissa verktyg kör
  dem av sig själva. `git describe --tags` säger `provbygge`, och det är standardversionen i
  `tools/build_docs.sh`. Varje bygge blir dessutom en ny release för den som bevakar repots
  releaser.
- Rättning: skapa förhandsversionen en gång. Byt sedan zip-filen (`gh release upload --clobber`)
  och texten (`gh release edit`), och låt taggen stå. Texten säger redan vilken commit det är.
- Test: `review_0091_the_pre_release_and_its_tag_stay_and_the_zip_is_replaced`, ignorerat.

**5 (liten). Grenens test läser arbetsflödets text, inte vad jobbet gör.**

- Tre fel som jag planterade klarade grenens test: en nyckelsökning som hittar en nyckel men inte
  stoppar jobbet (`exit 1` borttaget), en borttagning av en annan release (`v0.8.0`) och fler
  rättigheter (`actions: write`, `id-token: write`).
- Mitt test kör jobbets två steg med ett eget `gh` och fångar alla tre, och felet att zip-filen
  görs före sökningen.
- Förslag: flytta det till `release.rs`.
- Test, grönt: `review_0091_the_publication_runs_as_written_and_stops_on_a_key`.

**6 (liten). Det vännerna läser.**

- Den nya delen av Instruktioner.txt säger inte "packa upp zip-filen". Texten till releasen gör
  det. I Utforskaren går det att öppna zip-filen och dubbelklicka på `.cmd`-filen där inne. Då
  ligger `vy-shell.exe` inte bredvid, och det svarta fönstret säger att Windows inte hittar den.
- Stycket som grenen ändrade säger fortfarande att Intygs ABI 1.4 är "under arbete och inte finns
  i någon släppt klient". Den är fryst sedan v0.7.0. Stycket säger också att Arena använder ABI 1.1
  och 1.3. Arena kräver ABI 1.6, som är under arbete och inte finns i någon släppt klient.
  Listan "NYTT i det här provbygget" beskriver ett äldre bygge.
- Texten till releasen säger inte att ABI:t inte är fryst, som artefaktens namn gör
  (`ofryst-abi`). Den kunde säga "ladda ner igen om Arena slutar fungera".
- Om servern är ID-tjänst kan Arena efter första klicket fråga om sidan får veta vem spelaren är,
  eller be spelaren logga in. Ingen av texterna nämner den frågan.
- Test: `review_0091_the_instructions_for_friends_are_true_today`, ignorerat.

**7 (liten). Text som säger det gamla.**

- Tre ställen i hotanalysen säger fortfarande att ett misslyckat uppslag inte ger någon fråga:
  avsnittet om regeln, punkt 4 och tabellen med tester. Det nya avsnittet står sist, så läsaren
  möter det gamla först.
- Kommentarerna till `Fetched::unconfirmed` i `fetch.rs` och till `unconfirmed_grants` i
  `policy.rs` säger "no record".
- I SPEC kan "uppslaget av den" läsas som uppslaget av posten. "Uppslaget av `_vy.<värd>`" är
  tydligare.
- Test: `review_0091_no_text_still_says_a_failed_lookup_asks_nothing`, ignorerat. Det prövar inte
  meningen i SPEC.

## Det jag inte prövade

Jag har inte prövat Windows, och därmed inte `DnsQuery_UTF8` eller vilket fel ägarens dator får.
Jag har inte prövat GitHub heller: arbetsflödet körde jag inte, och vad `gh` gör mot det riktiga
API:t vet jag från dokumentationen. Det gäller `--cleanup-tag`, `--latest=false` och notisen till
dem som bevakar releaser. Vad SmartScreen och Smart App Control säger på en ny dator har jag inte
sett. Jag körde inte heller `cargo test --workspace`, modulgrinden, konformansen eller
prestandagrinden.

## Rekommendation

Rätta fynd 1 åt det håll ägaren väljer. Jag föreslår sätt (a), bara `net` efter ett misslyckat
uppslag: Arena når då sin server, och den frysta bilagan betyder det den betydde. Skriv om
hotanalysens argument (fynd 2), så att beslutet fattas på rätt grund, och slå sedan ihop. Be
ägaren köra provbygget en gång och skicka loggraden: säger Windows "ingen post" med en felkod som
`dns.rs` inte känner, är det där rättningen hör hemma. Fynd 3 och 4 rör samma rader och kan tas i
samma vända. Fynd 5–7 är små.

## Efter granskningen

Rättat av författaren i grenen. Granskarens tester för fynd 1, 3, 4, 6 och 7 är inte längre
ignorerade.

- **Fynd 1** (sätt a, som granskaren föreslog). SPEC-7.4.7 säger igen bara "saknar `v=vy1`-post".
  Ett misslyckat uppslag har en egen mening, SPEC-7.4.8: frågan om `net` och inget annat, inte
  `identity`. SPEC-G.2.7 betyder alltså det den betydde. SPEC-7.4.3 och SPEC-11.3.8 nämner båda
  undantagen. Ett nytt test, `spec_7_4_8_a_failed_lookup_asks_about_net_alone`. Följden för ägaren:
  på en dator där uppslaget misslyckas går Arena att spela, men inställningarna följer inte
  kontot där förrän uppslaget fungerar.
- **Fynd 2** (ägarens beslut, avgjort av författaren tills ägaren säger annat): ändringen står
  kvar, så att Arena går att spela på fler datorer. Hotanalysens nya avsnitt säger nu rakt ut att
  en sajt med DNS-post bara skyddas för dem vars uppslag fungerar, och att rättningen hör hemma i
  `dns.rs` om loggen visar att Windows menar "ingen post". Granskarens test för läget visar nu
  `identity` nekad efter ett misslyckat uppslag.
- **Fynd 3.** Bara byggjobbet avbryts av en nyare push; publiceringen gör klart det den börjat.
- **Fynd 4.** Förhandsversionen och taggen görs en gång och står kvar. Vid varje bygge byts
  zip-filen (`gh release upload --clobber`) och texten (`gh release edit`). Granskarens körning av
  jobbet med ett eget `gh` väntar sig nu de anropen.
- **Fynd 5.** Granskarens test står kvar i `crates/vy-cli/tests/review_0091.rs`.
- **Fynd 6.** Instruktionerna säger att zip-filen ska packas upp först, att Arena kräver ABI 1.6
  och att Intygs ABI 1.4 finns från 0.7.0, och de nämner frågan om Vy-ID. Listan med nyheter är
  dagens. Texten till releasen säger, när ABI:t inte är fryst, att man laddar ner igen om Arena
  slutar fungera.
- **Fynd 7.** Hotanalysens regel, punkt 4 och tabell, och kommentarerna i `fetch.rs` och
  `policy.rs` säger det som gäller. SPEC-7.4.8 säger "uppslaget av `_vy.<värd>`".

