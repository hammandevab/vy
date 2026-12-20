# Granskning 0147 – publicera på vyber.se (bygg steg 1)

Granskat: `7ebcc26` på grenen `bygg-publicera`, nio commits ovanpå `429d462`. Jag skrev inte koden
och har inte ändrat i den. Mina prov körde jag i en kopia under `/tmp`; de är inte incheckade.

**Dom.** Slå ihop när fynd 1 är rättat: två meningar i specen säger nu emot den nya. Klientens regel
(SPEC-7.4.9) håller. Jag hittade ingen väg att få en delegering att gälla för fel värd, fel nivå
eller en värd med egen post, och en delegering som inte håller ger begränsat läge utan fråga. En
användares värd når ingenting av sajtens. Sätt ändå inte på `VY_SIDOR_ZONE` förrän fynd 2–5 är
rättade:

- "Börja om" låter vem som helst med en publiceringsnyckel registrera sin egen signeringsnyckel
  (fynd 2);
- den som har besökt en sida före "Börja om" ser den i begränsat läge för alltid, och ingen text
  säger det (fynd 3);
- fyra tysta anslutningar utan nyckel stänger alla uppladdningar (fynd 4);
- ägarens steg står i fel ordning och saknar en sak som kan stänga alla användares sidor (fynd 5).

**Vad ändrades.**

- Klienten: en värd utan egen `_vy`-post får sina nycklar av zonen en etikett upp. Det kräver att
  `_vy.<zon>` har `v=vy1; d=<nyckel>` och att värden serverar `/.well-known/vy-delegation` med en
  rad som zonen har signerat för just den värden (`vy-manifest/delegation.rs`, `vy-proto/fetch.rs`).
  Regeln når användarna med nästa släppta klient.
- Servern (`sidor.rs`): med `VY_SIDOR_ZONE` serverar `<namn>.<zon>` bara paket, blobbar, nyckeln
  och delegeringen. På sajtens värd finns `/_vy/sidor/` för session med intyg, nycklar,
  uppladdning och borttagning. Utan variabeln är allt av.
- Nytt är också `vy-dev publish`, `--save-key` och `unpublish`, sidan `publicera`, planen och
  hotanalysen.

**Spec-id som berörs.** SPEC-7.4.9 är ny, och SPEC-7.4.5 hänvisar dit. Båda står i §7.4, som inte
är fryst. SPEC-7.4.3 och SPEC-7.4.7, som bilaga G hänvisar till, är orörda och handlar om samma
sak. G.2.7 stämmer: en delegerad sida är inte i begränsat läge, och en misslyckad delegering ger
ingen fråga. SPEC-7.4.2 och SPEC-7.6.3 säger nu emot (fynd 1).

**Risk.** Förtroendet för användarnas värdar flyttar från DNS till zonens nyckel på serverns volym.
Den som tar sig in i servern kan få nya besökare att lita på en egen nyckel för varje användares
värd. Det står i hotanalysen (punkt 5) och är priset för en jokerpost. Felen i servern drabbar dem
som publicerar, inte sajtens egna sidor.

**Bevis.**

- `cargo fmt --all --check`: rent. Clippy för `vy-proto`, `vy-manifest`, `vy-serve` och `vy-dev`
  med `--all-targets -D warnings`: rent.
- Tester:
  - `cargo test -p vy-manifest -p vy-proto -p vy-dev`: gröna.
  - `vy-serve --test sidor`: 2 av 2. `vy-serve --lib sidor`: 7 av 7.
  - `vy-cli --test release --test review_0115`: 19 av 19. `vy-shell --lib restriction`: 3 av 3.
  - `publicera`: fmt och 7 nativa tester.
- `spec_trace.py`: 306 av 306. `cargo test -p vy-cli frozen`: 8 gröna, plus
  `abi_dump_matches_the_frozen_listing`.
- Fem mutationer i kopian (fråga 5).
- Prov mot en `vy-serve` på loopback i kopian: varianter av `Host`, absolut form, `X-Forwarded-Host`,
  ingen `Host`, "Börja om" med en gammal nyckel (fynd 2) och fyra tysta uppladdningar (fynd 4).

**Nya beroenden.** Inga nya paket i `Cargo.lock`. `vy-dev` använder `ureq`, som trädet redan har för
`vy-proto`. Testberoendena `vy-id` och `wat` finns redan.

**Hotbild.** Ingen ABI-import. Klienten får en ny väg till förtroende, och servern tar för första
gången emot främlingars innehåll; hotanalysen finns. Den stämmer med koden utom på tre punkter:
punkt 2 (fynd 2), punkt 4, där ingen nyckel behövs (fynd 4), och punkt 8 (fynd 6).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Regeln | **Håller.** *Två nivåer ned:* zonen är alltid namnet en etikett upp. `x.ada.sidor…` slår därför upp `_vy.ada.sidor…`, som jokern svarar på utan `d=`, och SPEC-7.4.7 gäller som förut (testat). *Egen post:* zonen frågas aldrig, inte heller när posten säger emot nyckelfilen (testat). *Zonen själv:* dess post `v=vy1; d=` läses som en post som inte går att läsa, och det ger begränsat läge utan fråga. Servern svarar 404 där. *`www.vyber.se`* har egen post. *En värd utanför zonen* har en annan zon. *Fel värd:* raden binder värdens namn byte för byte. *Namnens form:* klientens adress tar bara gemena `a-z0-9.-`, utan punkt först, sist eller två i rad. Versaler, en avslutande punkt och Unicode når alltså aldrig jämförelsen, och punycode jämförs som ASCII. *En gammal rad efter "Börja om":* den går aldrig ut, men bara den som serverar på värden, alltså servern, kan visa den, och servern kan ändå göra nya. En ny zonnyckel gör gamla rader ogiltiga. *En rad från en annan värd* håller inte. *Misslyckad delegering:* `DelegationFailed`, ingen fråga och ingen pinne (testat, och prövat med mutation). *Makten:* den som har zonen i DNS kunde redan sätta varje värds post. Det nya är att nyckeln ligger på serverns volym (se Risk). En publik suffix som `co.uk` kan delegera, men värden måste själv servera filen, så det ger ingen ny makt. *Fryst:* testet är grönt, och §7 är inte fryst. Felet är SPEC-7.4.2 och 7.6.3 (fynd 1). |
| 2. Origin | **Håller.** `route` frågar `zone_host` före varje annan väg. En värd i zonen besvaras bara av `serve_host`, som tar `GET` och `HEAD` av fyra slags vägar. *Prövat över socket:* användarens värd med versaler, med avslutande punkt, med `:443` och med blanksteg först ger användarens sidor och inget annat. `/_vy/id/nonce` på värden ger 400 (blobvägen). En absolut adress i begäran tar sig inte över åt något håll. Utan `Host` svarar sajten. *`X-Forwarded-Host`* går före `Host` också utan `--behind-proxy`, så den som skickar rubriken väljer själv vad den ser. Mer än så ger den inte: sajten sätter inga kakor, och en sida kan inte sätta rubriker (SPEC-5.2.7). Railway skriver dessutom över rubriken. *Intyg:* `check` kräver `vy://www.vyber.se`, så en användares sida får aldrig en biljett. *Namn:* ett namn har bara `a-z0-9_` och börjar med en bokstav. Bytet `_`→`-` är därför ett till ett, och `a_b` och `a-b` kan inte krocka (`a-b` är inget namn). De reserverade namnen är testade. Om punycode, se fynd 9. |
| 3. Uppladdningen | **Delvis.** *Nyckeln:* servern har bara dess SHA-256 och slår upp den i en tabell. Att jämföra hashar läcker inget om nyckeln. "Ta bort" gäller genast (prövat med mutation), utom för en uppladdning som redan är förbi nyckeln, i högst 120 s. *Före läsningen* prövas längden, nyckeln och signeringsnyckeln. Antalet sidor, kontots byte och zonens tak prövas först efter läsningen (högst 8 MiB, 30 gånger i timmen). *Sidnamn:* bara `a-z0-9_-`, med bokstav eller siffra först. Katalogerna heter efter kontonumret i hex. Det finns ingen väg ut. *Samtidiga uppladdningar:* en åt gången per konto. Sista prövningen och skrivningen sker under samma lås, så två samtidiga kan inte passera taket. *Disken:* bara zonens tak, servern prövar inte fritt utrymme (fynd 5). *Spärren:* fynd 6. *Börja om:* fynd 2 och 3. *Tysta anslutningar:* fynd 4. |
| 4. Hemligheter | **Håller.** `zone.key` görs med `create_new` och 0600. Loggen och `/.well-known/vy-dns` får bara den publika raden. *Publiceringsnycklar:* servern har bara deras SHA-256. Loggen får metod, väg, status och längd, aldrig kroppen. `vy-dev` skriver aldrig ut nyckeln. `--save-key` skriver först en ny fil med 0600 och byter sedan dess namn, och `publish.key` är 0600 som dev-nyckeln. Nyckeln syns dock i terminalen medan den klistras in, och `--to` skickar den till vilken sajt som helst (fynd 8). |
| 5. Fäller testerna? | **Ja, utom för en kontroll.** Fem mutationer i kopian: *(1)* Utan kontrollen av värdens namn faller ett test i `vy-manifest` och ett i `vy-proto`. *(2)* Ger en misslyckad delegering en fråga i stället för begränsat läge faller `…restricts_without_a_question`. *(3)* Utan signeringsnyckelns båda kontroller faller `the_publishing_key_and_the_signing_key_are_both_needed`. *(4)* Lämnar "Ta bort" nyckeln kvar faller samma test. *(5)* Tar jag bara bort kontrollen före läsningen faller inget test: kontrollen efter läsningen vägrar ändå, men först när kroppen är läst. |
| 6. Ägarens steg | **Inte kompletta** (fynd 5). Simply, ACME, TXT, Railways domän och `VY_SIDOR_ZONE` finns med. Railways dokumentation stämmer med planen: en jokerdomän ger två CNAME (jokern och `_acme-challenge`) och en TXT, och Hobby ger två anpassade domäner per tjänst. De öppna frågorna står rakt i planen (1 och 2) och i hotanalysen ("Öppet"): egen domän eller Public Suffix List, och vad som görs med spärrade konton. |

## Fynd

**1 (före merge). SPEC-7.4.2 och SPEC-7.6.3 säger emot SPEC-7.4.9.**

- Enligt 7.4.2 publiceras nyckeln "i DNS TXT `_vy.<värd>` och på `/.well-known/vy-key`; båda måste
  stämma vid första besök". En delegerad värd har ingen sådan post och litas ändå på.
- Enligt 7.6.3 bedöms en origin utan logg "enbart enligt SPEC-7.4.2–7.4.6".
- Ingen av meningarna är fryst, och bilaga G hänvisar inte till dem. Lägg till "eller i en
  delegering (SPEC-7.4.9)" i 7.4.2 och SPEC-7.4.9 i 7.6.3. Gör det i ett `spec:`-commit, med
  testerna som refererar dem.
- I samma commit: enligt 7.4.9 ger det begränsat läge när "en post som börjar med `v=vy1; d=`"
  inte går att läsa. Koden vägrar bara när ingen `d=`-post går att läsa, som den gör med
  `k=`-posterna. Skriv meningen som koden gör.

**2 (före påslag). "Börja om" öppnar kontot för varje publiceringsnyckel.**

- `restart` glömmer signeringsnyckeln men låter publiceringsnycklarna gälla. Nästa uppladdning med
  någon av dem registrerar sin egen signeringsnyckel. Prövat i kopian: efter "Börja om" gav en
  gammal nyckel med en annan signeringsnyckel 200, och användarens egen fick sedan 403.
- Det är just läget efter en läckt nyckel. Hotanalysens punkt 2 lovar att en publiceringsnyckel
  ensam bara kan ta bort sidor, och "Börja om" är det en användare trycker på när något verkar fel.
  Tjuven kan hinna först, och besökare som kommer under tiden pinnar tjuvens nyckel.
- En uppladdning som har passerat den första kontrollen när "Börja om" kommer registrerar också sin
  nyckel, eftersom den andra kontrollen godtar att ingen nyckel är registrerad.
- Rättning: låt `restart` ta tillbaka alla publiceringsnycklar och säga det. Ett annat sätt är att
  registrera signeringsnyckeln på `publicera` i stället för vid första uppladdningen. Lägg till ett
  test som prövar en gammal nyckel efter "Börja om".

**3 (före påslag). Efter "Börja om" eller en förlorad `publish.key` ser varje tidigare besökare
sidorna i begränsat läge, för alltid.**

- Klienten har den gamla nyckeln pinnad (SPEC-7.4.4). En ny nyckel godtas bara genom `next_key_id`
  i ett manifest som är signerat med den gamla, och klienten har inget sätt att glömma en pinne.
- Det står varken i planen, i hotanalysen, i texten vid "Börja om" eller i det `vy-dev publish`
  skriver. `vy-dev` säger "keep it", inte att man ska göra en kopia.
- Rättning: säg det på `publicera` vid "Börja om" och i planen. Låt `vy-dev publish` säga var
  nyckeln ligger och att den ska säkerhetskopieras.

**4 (före påslag). Fyra tysta anslutningar utan nyckel stänger alla uppladdningar.**

- `upload` tar en av de fyra platserna innan de 65 byte som bär nyckeln är lästa. Den läsningen har
  ingen tidsgräns, eftersom `tiny_http` inte har några.
- Prövat: fyra `POST /_vy/sidor/upload/x` med `Content-Length: 5000` och ingen kropp. Nästa riktiga
  uppladdning fick 503, och 200 när de fyra hade stängts.
- Railways kant stänger en begäran efter fem minuter utan data, så det räcker för angriparen att
  ansluta på nytt.
- Resten av sajten påverkas inte. Svaret 503 kom genast från en arbetstråd, så arbetstrådarna hålls
  inte.
- Hotanalysen (punkt 4) nämner den tysta klienten men säger också att nyckeln prövas först. Någon
  nyckel behövs inte.
- Rättning: ta en plats först när nyckeln har prövats. Begränsa huvuden som ännu inte är lästa till
  ett fåtal per adress (`X-Real-IP` bakom Railway) och ett fåtal totalt.

**5 (före påslag). Ägarens steg: ordningen, citattecknen och volymen.**

- *Ordningen.* Planen börjar hos Simply, men posterna där får man av Railway (målet,
  `_acme-challenge` och TXT-posten). Raden för `_vy.sidor` finns först när servern har startat med
  zonen. Rätt ordning:
  1. lägg till domänen hos Railway;
  2. lägg in de tre posterna hos Simply;
  3. sätt `VY_SIDOR_ZONE`;
  4. lägg in raden från loggen eller `/.well-known/vy-dns` som TXT-post för `_vy.sidor`.
- *Citattecken.* Skrivs värdet in med citattecknen från zonfilsraden går posten inte att läsa. Då
  körs varje användares sida i begränsat läge utan fråga, vilket är värre än ingen post alls. Skriv
  att värdet är `v=vy1; d=…` utan citattecken.
- *Volymen.* Servern prövar inte fritt utrymme, bara zonens tak på 2 GiB. Railway ger Hobby 5 GB som
  standard, och ID-tjänsten och Brevs relä delar volymen. Planen bör säga: se volymens storlek och
  sätt `VY_SIDOR_MAX_MB` så att allt får plats.
- *Kontroll efteråt.* `dig TXT _vy.sidor.vyber.se` och `dig x.sidor.vyber.se`, och
  `https://x.sidor.vyber.se/` ska ge 404 från `vy-serve` med ett giltigt certifikat. Enligt Railway
  kan certifikatet ta upp till 72 timmar, och en CAA-post måste tillåta Let's Encrypt.
- Om Simply tar `*` som namn är fortfarande oprövat, och planen säger det.

**6 (före påslag, ägarens beslut). Spärren håller inte kvar filerna.**

- Planen säger att filerna ligger kvar så att innehållet kan visas för den som frågar. Men ett
  spärrat konto kan ändå öppna `publicera` och ta bort sina sidor med "Ta bort" eller "Börja om",
  och det kan ta bort hela kontot.
- Planen säger att en spärrad värd svarar 404. Koden och hotanalysen säger 410.
- Ägaren beslutar tillsammans med öppen fråga 2: vägra `remove` och `restart` för ett spärrat
  konto, eller låt en spärr flytta filerna åt sidan.

**7 (bra att veta). `publicera` syns på www.vyber.se vid nästa driftsättning, inte först när zonen
sätts på.** `publish_site.sh --list` tar med sidan, eftersom ABI 1.4 är släppt, och `release.rs`
räknar med det. Utan zonen slutar flödet, efter frågan om identitet, med "Sajten tar inte emot
användares sidor." Vill ägaren inte det får sidan vänta, som Arena.

**8 (bra att veta). `vy-dev publish --to <sajt>` skickar den sparade nyckeln till vilken sajt som
helst.**

- Det finns en enda `publish.token`, inte en per sajt. En agent som luras att ange en annan sajt
  med `--to` lämnar ut nyckeln. Med den kan man ta bort sidor, och med fynd 2 mer än så.
- Spara sajten tillsammans med nyckeln och vägra skicka den till en annan.
- `--save-key` visar dessutom nyckeln på skärmen medan den klistras in.

**9 (bra att veta). Punycode.** Ett konto som heter `xn__…` publicerar på `xn--….sidor.vyber.se`,
som en webbläsare kan visa som Unicode. Låt inte namn med `__` på plats 3–4 publicera, eftersom RFC
5891 reserverar `--` där. Ett namn som slutar med `_` ger en etikett som slutar med `-`.

**10 (bra att veta). En begäran som kostar ett helt konto.**

- En blob som inte finns, och `/`, packar upp alla kontots sidor som inte ligger bland de 256 MiB i
  minnet. Det kan vara upp till 20 paket och 32 MiB.
- När zonen har mer än 256 MiB kan vem som helst få varje `GET` att kosta så mycket, på sajtens
  fyra arbetstrådar, genom att växla mellan värdarna. Jag har inte mätt det.
- En tabell från blobbens hash till sidan, gjord vid uppladdningen, tar bort kostnaden.

**11 (bra att veta). Smått.**

- Kontrollen av signeringsnyckeln före läsningen har inget test (fråga 5).
- Antalet sidor, kontots byte och zonens tak kan prövas före läsningen, eftersom längden är känd.
- `X-Forwarded-Host` bör bara läsas med `--behind-proxy`.
- Planen säger att uppladdningen skickar `Authorization: Bearer`, men koden lägger nyckeln i
  kroppen.
- Felet för ett ogiltigt sidnamn säger "at most 40". Gränsen är 64.

## Inte prövat

- hela `cargo test --workspace` och clippy för hela arbetsytan;
- modulgrinden (wasm-bygget och wasm32-clippy), konformansen med `publicera`s fyra guldbilder och
  prestandagrinden;
- `publicera` i VyberWeb mot en riktig server, och hur `vy-shell` visar `DelegationFailed`;
- riktig DNS: jokern hos Simply, CNAME-kedjan till Railway i klientens uppslag (bara läst i koden),
  Railways certifikat och uppslaget i Windows;
- vad fynd 10 kostar.

**Rekommendation.** Merge efter fynd 1. Sätt på `VY_SIDOR_ZONE` först när fynd 2–5 är rättade och
ägaren har beslutat om fynd 6.

## Efter rättningen

Granskat: `7a75f35`, fem commits ovanpå `ff04dac` (`5117b17`, `73079df`, `07c3999`, `f82b279`,
`7a75f35`). Fynd 6 har ägarens ombud beslutat så som det står.

**Dom.** Slå ihop. Ägaren får sätta på `VY_SIDOR_ZONE` när hans steg i DNS är gjorda och
kontrollerna i planen ger rätt svar. Det som är kvar gäller bara uppladdningarnas tillgänglighet
och bör rättas snart, men det stoppar inte påslaget: ett huvud har tio sekunder per läsning, inte
tio sekunder totalt (fynd 4).

| Fynd | Läge |
| --- | --- |
| 1 | **Rättat.** SPEC-7.4.2 och 7.6.3 nämner delegeringen. 7.4.9 säger "en post som börjar med `v=vy1; d=` men ingen sådan post som går att läsa", som koden gör. Ändringen ligger i ett eget `spec:`-commit med sina tester. |
| 2 | **Rättat.** `restart` tar bort alla publiceringsnycklar under samma lås som glömmer signeringsnyckeln. Innan en uppladdning skriver något och registrerar en nyckel prövar den, under samma lås, att publiceringsnyckeln fortfarande gäller. En "Börja om" hamnar alltså antingen före den prövningen, och då vägras uppladdningen, eller efter skrivningen, och då tas den bort. Ett nytt test trycker "Börja om" mitt i en kropp. Tar jag bort prövningen faller testet. |
| 3 | **Rättat.** `publicera`, `vy-dev publish` och planen säger att den som har besökt sidorna ser dem utan rättigheter för alltid, och att man ska spara en kopia av `publish.key`. |
| 4 | **Delvis.** En anslutning utan nyckel tar inte längre någon av de fyra platserna, och högst 16 huvuden får vara på väg, två från en adress. Men tiden gäller varje läsning för sig: en klient som skickade en byte var tredje sekund hade efter 30 s fått 10 av 65 byte igenom och fortfarande inget svar. Tolv sekunders paus gav 408. Med åtta adresser, eller billiga IPv6-adresser, går alla 16 platser att hålla i minuter. Det stoppar bara uppladdningar. Rättning: en tidsgräns för hela huvudet, och IPv6 räknat per /64. |
| 5 | **Rättat.** Stegen står i rätt ordning, med citattecknen, volymen, CAA och kontrollerna efteråt. Servern frågar volymen (`statvfs`) och lämnar 512 MiB fritt, och testet faller om prövningen tas bort. Om Simply tar `*` är det första ägaren prövar. |
| 6 | **Beslutat och byggt.** Ett spärrat konto får 403 för allt utom `state`, och värden svarar 410. Ett spärrat konto som tar bort sig självt ligger kvar dolt tills ägaren använder `VY_SIDOR_REMOVE` eller häver spärren. |
| 7 | **Rättat.** `publicera` frågar `/_vy/sidor/on` innan den frågar vem användaren är, och säger "Inte påslaget än". Sidan finns kvar på sajten. |
| 8 | **Rättat.** Nyckeln sparas med sin sajt, och `VY_PUBLISH_KEY` gäller den sajt som `VY_PUBLISH_SITE` säger. Nyckeln visas inte medan den klistras in. Windowskoden har jag typkontrollerat och kört clippy på mot `windows-sys` 0.61.2 för `x86_64-pc-windows-gnu`, i en egen liten låda; den är inte körd. Avbryts `vy-dev` med Ctrl+C medan nyckeln klistras in, står ekot kvar avslaget i en Unix-terminal. |
| 9 | **Rättat.** Namn med `--` på plats 3–4 och namn som slutar med `-` kan inte publicera. |
| 10 | **Rättat.** Varje sida har en `.idx`-fil. En blob som inte finns, och listan på `/`, packar inte upp något. |
| 11 | **Rättat.** Kontrollerna före läsningen har ett test. Kvoterna prövas mot längden i huvudet. `X-Forwarded-Host` läses bara med `--behind-proxy`, och det har Railway. Planens text om `Bearer` och felets "40" är rättade. |

**`tiny_http`.** Ändringen är liten: fyra filer, och punkt 9 i `VY.md` beskriver den. Den gör
ingenting förrän en hanterare anropar `set_read_timeout`, och det gör bara `vy-serve` för
uppladdningar. Varje anslutning håller ett handtag till (`try_clone`), alltså tre i stället för två.
Anslutningen stängs ändå med `shutdown`, så det extra handtaget håller den inte öppen. Tidsgränsen
sitter kvar på anslutningen, men uppladdningens svar avslutar anslutningen (`end_connection`),
så ingen senare begäran läses under den. Ett fel från `try_clone` ger en uppladdning utan
tidsgräns, som förut. Ombudets öppna punkt, att tysta anslutningar får andra att vänta i
bibliotekets trådpool, såg jag inte: på loopback svarade sajten genast med två och med sex tysta
uppladdningar öppna.

**Bevis.**

- `cargo fmt --all --check` och clippy för `vy-proto`, `vy-manifest`, `vy-serve` och `vy-dev`: rent.
- Tester: `vy-manifest`, `vy-proto` och `vy-dev` gröna. `vy-serve`: 103 av 104 i biblioteket, och
  `sidor`, `id` och `end_to_end` gröna. `vy-cli --test release --test review_0115`: 19 av 19.
  `publicera`: fmt och 9 tester.
- Felet i `vy-serve` är `arena_is_played_over_a_socket`. Det kommer av att `target/rooms/arena.wasm`
  i arbetskatalogen är gammal: med en nybyggd regelmodul i en kopia var testet grönt. Arenas källa
  är inte ändrad på grenen.
- `spec_trace.py`: 306 av 306. `cargo test -p vy-cli frozen`: 8 gröna, plus
  `abi_dump_matches_the_frozen_listing`.
- Mutationer i kopian: prövningen av publiceringsnyckeln vid slutet, och prövningen av fritt
  utrymme. Båda fäller ett test.
- Prov mot en `vy-serve` på loopback: ett huvud som kommer droppvis, och tysta uppladdningar bredvid
  vanliga `GET`.
- Inte kört: konformansen med `publicera`s nya guldbilder, modulgrinden, `tiny_http`s egna tester
  och Windows.

**Rekommendation.** Merge. Ägaren får sätta på `VY_SIDOR_ZONE` efter sina steg i DNS. Rätta
tidsgränsen för hela huvudet (fynd 4) i nästa PR.

### Windows (0975fce)

**Dom.** Godkänt. Ändringen är liten och säker på både Unix och Windows.

- **`tiny_http`:** den läsande halvan har nu sitt handtag som `Arc<Connection>` och läser och
  skriver genom `&Connection`, med standardbibliotekets `Read` och `Write` för `&TcpStream` och
  `&UnixStream`. Det tillkommer ingen `unsafe`. En begäran sätter tidsgränsen på just det handtag
  som läsningen går genom. `try_clone` för tidsgränsen är borta, så en anslutning har åter två
  handtag i stället för tre. Anslutningen stängs med `shutdown` som förut, och ett handtag som en
  begäran fortfarande håller kan inte hålla den öppen. Skrivhalvan är orörd.
- **`vy-serve`:** `read_head` svarar 408 när tidsgränsen inte går att sätta, i stället för att
  vänta utan gräns. Det rättar också det jag lämnade kvar i fynd 4: före varje läsning får
  anslutningen bara vänta den tid som är kvar av huvudets tio sekunder, och trickeltestet håller
  tiden mellan 9,5 och 13 s. IPv6 räknas fortfarande per hel adress, inte per /64.
- **`windows-sys`:** bara en ny feature, `Win32_Storage_FileSystem`, på den version 0.61.2 som
  trädet redan har. `Cargo.lock` får ingen ny version. `GetDiskFreeSpaceExW` får en
  NUL-avslutad bred sträng och skriver bara det första värdet, det utrymme processen får använda,
  där en kvot räknas med.
- **Testerna:** varje socket har en gräns på 30 s, så ett test faller i stället för att hänga.
  Trickeltestet godtar också en återställd anslutning, som Windows kan ge. Det kräver fortfarande
  att servern skär av anslutningen i tid.

**Bevis.**

- `cargo check -p tiny_http --target x86_64-pc-windows-gnu`: rent.
- `free_bytes` för Windows, kopierad till en egen liten låda: `cargo clippy --target
  x86_64-pc-windows-gnu -D warnings` med `windows-sys` 0.61.2: rent.
- På Linux:
  - fmt och clippy för `vy-serve` och `vy-dev`: rent;
  - `vy-serve`: 110 av 110 i biblioteket och `sidor`, `id` och `end_to_end` gröna, med Arena
    överhoppat som förut, eftersom regelmodulen i arbetskatalogen är gammal;
  - `vy-dev`: grönt;
  - `cargo test -p vy-cli frozen`: grönt;
  - `spec_trace.py`: 308 av 308.
- Inte kört: något på Windows. Det kör CI.
