# Granskning 0146 – webbvisningen: Vy-ID i webbläsaren (W4 steg C)

Granskat: `403c228` på grenen `webb-arena`, fyra commits (`6802be5`, `8c51558`, `d4f7c75`,
`403c228`) ovanpå `78910c0`. Jag skrev inte koden och har inte ändrat i den. Mutationer och prov
körde jag i en kopia under `/tmp`. Kärnan byggde jag i en mapp i arbetskopian. Båda är borttagna.

**Dom.** Slå ihop, men sätt inte `VY_WEBB_ISSUER_KEY` på www.vyber.se förrän fynd 1 är rättat och
ägaren har tagit ställning till fynd 2. Utan nyckeln kopplar sajten ingenting, så det som slås ihop
ändrar inget för besökarna.

Grunden håller. Jag hittade ingen väg att få ett webbcertifikat för någon annans konto utan att
kontots ägare själv godkänner en kod. Jag hittade inte heller någon väg för ett webbcertifikat att
gälla utanför sajtens egen `check`.

- Fynd 1: när en koppling tas bort fortsätter webbläsaren att kunna spara i upp till 12 timmar.
- Fynd 2: den kända risken med koder som godkänns på en annan enhet (nätfiske). Den ska vara ägarens
  beslut, inte en bieffekt.

**Vad ändrades.**

- ID-tjänsten har sex nya verb:
  - `webb-begin`, `webb-cert` och `webb-end` görs med webbläsarens egen nyckel.
  - `webb-approve`, `webb-list` och `webb-remove` görs med identitetens eget intyg.

  Webbcertifikaten är `VYC1` från `webb.<värd>` med en egen nyckel. De gäller ett dygn och förnyas
  högst 30 dagar. `check` godtar dem bara medan kopplingen finns.
- `vy-serve` läser nyckeln ur `VY_WEBB_ISSUER_KEY`. Visningens sida säger i `<meta name="vy-id">`
  att sajten kopplar webbläsare.
- Kärnan och huvudtråden ger `identity` bara till en sida med egna rum, och bara när huvudtråden
  erbjuder det. Då når sidan också `/_vy/id/nonce` och `/_vy/keep/<sida>/`.
- Nyckeln görs med WebCrypto, går inte att läsa ut och sparas i IndexedDB. Frågan står i raden.
  Musens lås släpps först med `b = 2`, och Tillåt räknas först efter 0,7 s.
- Den nya sidan `koppla` har tre konformansfall. SPEC-7.2.7 är ny, och SPEC-7.2.3 och SPEC-7.2.6
  har ändrats. Hotanalysen, W4.md och README har fått nya stycken, och Dockerfile en kommentar.

**Spec-id som berörs.** SPEC-7.2.3, SPEC-7.2.6 och den nya SPEC-7.2.7. De står i §7.2, som inte är
fryst. De hänvisar till G.2.1, G.2.4, G.2.5, E.2.4, 9.5.6 och 11.3.8 utan att ändra dem.
`docs/SPEC-fryst.txt` och `docs/ABI-*.md` är orörda.

**Risk.** Ett fel här låter någon vara någon annan på sajtens sidor. Den kan då läsa och skriva det
Arena sparar under kontot, och använda allt som senare tar `check`. Brev och andra sajter nås inte.

**Bevis.**

- `cargo fmt --all --check` ger ingen diff. `cargo clippy -p vy-id -p vy-serve --all-targets -- -D
  warnings` ger inga varningar.
- `cargo test -p vy-id`: 91 av 91 gröna. Sju av dem är nya för kopplingen och ett för plånboken.
- `cargo test -p vy-serve --lib`: 94 gröna. Ett test är ignorerat sedan tidigare (0111, fynd 5).
- De frysta delarna: 8 av 8 gröna, bland dem `spec_d_1_2_the_frozen_text_is_as_it_was_frozen`.
  `spec_trace.py`: 307 av 307.
- Kärnan byggd för wasm32 med `--locked`. `granskning.mjs`: 41 av 41 gröna.
- `browser.mjs --served` i Chrome 153 utan fönster: 72 kontroller, ingen föll. De prövar:
  - kopplingen med `vy-cli id`;
  - frågan, med låset släppt först (`b = 2`) och Tillåt avstängd i början;
  - att Arena sparar under kontot;
  - Ta bort i `koppla`, och Logga ut.
- Fem mutationer i kopian. Alla fälldes:
  - `check` utan kontrollen att kopplingen finns (`a_pairing_is_ended_from_either_side` faller);
  - `webb-cert` utan taket på 30 dagar (`codes_certificates_and_pairings_end`);
  - en kod som inte tas bort när den godkänns (två tester);
  - webbcertifikat godtagna för att godkänna, lista och ta bort (`a_web_key_pairs_nothing`);
  - `pageFetch` som släpper igenom noncen och förvaringen utan `identity` (testet för W4 steg B).
- Ett eget prov för fynd 1, se där.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import, men en ny väg till identiteten: webbläsaren. Hotanalysen har
avsnittet och tabellen. Den behöver två tillägg, se fynd 1 och 2.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| 1. Kopplingen | **Håller, utom fynd 1 och 2.** Se avsnittet under tabellen. |
| 2. Egen utfärdare | **Håller.** Se avsnittet under tabellen. |
| 3. Webbläsaren | **Håller.** Se avsnittet under tabellen. |
| 4. Brev | **Håller.** `spec_7_2_7_the_wallet_never_pins_a_web_certificate` visar att plånboken inte pinnar ett webbcertifikat. Reläet vägrar enligt koden, men det saknas ett test (fynd 5). |
| 5. 0,7 s och låset | **Håller i huvudsak.** Raden är alltid 44 px, så canvasen flyttar aldrig in under en knapp. Ingen annan sajt kan rama in sidan. Mot SPEC-11.3.8 finns två små luckor (fynd 4). |
| 6. Fäller testerna? | **Ja.** Alla fem mutationerna fälldes, se Bevis. |

**1. Kopplingen.**

- **Att gissa en kod.** En kod är 8 tecken ur 32. Tecknen väljs jämnt (`& 31`), så koden ger 40
  bitar. Den gäller i fem minuter.
- **Vad en gissning kräver.** Varje försök kräver ett eget konto och ett eget intyg. Ett konto får
  10 fel i timmen, och en adress får 120 anrop i minuten.
- **Hur sannolikt.** En miljon gissningar mot hundra väntande koder träffar ungefär en gång på
  10 000. En träff kopplar offrets webbläsare till angriparens konto, inte tvärtom.
- **Spärren efter 10 fel.** Den räknas på kontot som intygar. Ingen annan kan alltså spärra ditt
  konto.
- **Samma godkännande två gånger.** Noncen tas en gång. Koden tas bort när den godkänns, och
  mutationen fälldes.
- **Två godkännanden samtidigt.** Tjänsten ligger bakom ett lås. Det andra godkännandet får 404.
- **Ett webbcertifikat som godkänner.** Det kan inte godkänna, lista eller ta bort. Det visas av ett
  test och en mutation.
- **Taket på fem.** Den sjätte webbläsaren vägras, och det visas av ett test.
- **Förnyelse.** Ett nytt certifikat gäller till det som kommer först av ett dygn framåt och 30
  dagar efter godkännandet. Det visas av ett test och en mutation.
- **Att ta bort en koppling.** `check` prövar kopplingen varje gång, och mutationen fälldes.

**2. Egen utfärdare.**

- **Andra servrar vägrar.** `verify_assertion` vägrar ett webbcertifikat också när tjänsten finns
  bland de betrodda (`Error::Issuer`). Det gäller även när webbnyckeln läggs in under tjänstens
  namn. Ett test visar det.
- **Plånboken och reläet** prövar mot tjänstens egen nyckel och värd.
- **En läckt nyckel för webbutfärdaren räcker inte ensam.** `check` kräver också en koppling för
  just den webbnyckeln.
- **Var nyckeln läses.** Den läses en gång ur miljön i `main.rs`.
  - `Debug` skriver `WebbIssuerKey(..)`.
  - Ett felaktigt värde nämns bara med variabelns namn, och sajten körs då utan nyckel.
  - Tjänstens egen nyckel vägras.
- **Var nyckeln inte finns.** Dockerfile har bara en kommentar om den. Testerna gör en ny nyckel för
  varje körning, och CI och Windows-bygget sätter den aldrig.

**3. Webbläsaren.**

- **Nyckeln går inte att läsa ut.** Den görs med `generateKey(…, false, ['sign'])`. `exportKey`
  vägras i Node, och Chrome visar `extractable: false`.
- **Bara sajtens egna skript kommer åt den.** IndexedDB hör till en origin. Visningens CSP släpper
  bara in sajtens egna skript, med Trusted Types och `frame-ancestors 'none'`. Sajtens andra
  HTML-sidor har inget skript alls.
- **Hotanalysen säger det rakt ut.** Tabellen säger att varje skript från sajtens origin kan använda
  nyckeln.
- **Vad sidan kan få signerat.** Sidan får bara ett `VYA1` över `vy://<värd>` och sin egen fråga.
  Det börjar med taggen `vy-id assert 1`. Nyckelns tre andra signaturer börjar med `vy-id webb … 1`,
  så ett intyg kan aldrig bli någon av dem.
- **Vad sidan kan nå.** Sidan når inget `webb-*`-verb: både kärnan och `pageFetch` stoppar det.
- **Ett sparat ja.** Det gäller alla sajtens sidor med egna rum, på samma sätt som klientens ja
  gäller en origin.

## Fynd

**1 (före driftsättning). En borttagen koppling fortsätter att spara i 12 timmar.**

- `check` prövar kopplingen varje gång. Men `/_vy/keep/<sida>/open` ger en sessionsnyckel som
  gäller i 12 timmar (`SESSION_MS`), och `save` prövar bara den.
- Varken `webb-end`, `webb-remove` eller att kontot tas bort avslutar sessionen. Att kontot tas bort
  gäller sedan tidigare också VyberWeb.
- Prov i kopian: jag lade till ett steg efter `webb-end` i
  `spec_7_2_7_a_paired_browser_keeps_for_the_account`. `save` med den gamla sessionsnyckeln gav då
  200, och Ada läste sedan det nya värdet.
- Det är precis det här som ska fungera när någon hittar en främmande webbläsare (fynd 2).
  - `koppla` säger "Webbläsaren är inte längre du här".
  - Hotanalysen säger att en borttagen koppling "blir ingen i `check` med en gång".

  Det stämmer för `check`, men inte för det som sparas.
- Rättning: låt sessionen minnas vilken webbnyckel den öppnades med, och pröva kopplingen i `save`.
  Det går också att låta `unpair` stänga kontots sessioner. Lägg steget ovan i testet.

**2 (före driftsättning; ägarens beslut). Nätfiske med koden.**

- Den kända risken med koder går så här:
  1. En angripare öppnar sajten i sin egen webbläsare och får en kod.
  2. Angriparen lurar någon att skriva in koden på `koppla` ("skriv koden så får du …").
  3. Har användaren redan sagt ja till sajten i VyberWeb, till exempel för Arena, frågar klienten
     ingenting. Koden och ett tryck på Godkänn räcker.
- Angriparen är sedan användaren på sajtens sidor i 30 dagar.
  - Den läser och skriver det Arena sparar under kontot.
  - Den får tillgång till allt som senare använder `check`.
  - Den når inte Brev, inte andra sajter och inte lösenordet.
- Att byta lösenord tar inte bort kopplingen. Det stämmer med hur VyberWeb gör, men det är det
  användaren gör först. Bara Ta bort på `koppla` hjälper, och listan visar bara datum.
- Det som redan finns:
  - `koppla` varnar tydligt: "ingen från sajten ber dig om en kod".
  - W4.md säger att sidan medvetet inte visar när koden begärdes.

  Men hotanalysen säger inte rakt ut vad ett lurat godkännande ger.
- Förslag, det billigaste först:
  - Skriv in risken i hotanalysen.
  - Skriv i `koppla` att ett nytt lösenord inte tar bort en webbläsare.
  - Låt `webb-approve` säga hur gammal koden är och om den begärdes från samma adress. Det kan också
    göras av ett eget verb före godkännandet, med intyget. Låt `koppla` fråga en gång till när
    adressen är en annan.
- Det som blir kvar av risken bör ägaren godta uttryckligen.

**3 (liten). Ett nej sparas inte, och sidan ser om webbläsaren är kopplad.**

- SPEC-7.2.7 säger att visningen frågar "som SPEC-G.2.1 säger", och där sparas ett nej. Webbvisningen
  glömmer nejet efter besöket, vilket W4.md och hotanalysen också säger.
- En okopplad webbläsare ger `E_DENIED` direkt. En kopplad ger `E_GESTURE` eller en fråga, så sidan
  ser skillnaden.
- Ingen av delarna är farlig, eftersom alla sidor är sajtens egna. Men meningen bör säga det koden
  gör.

**4 (liten). Två luckor mot SPEC-11.3.8, som SPEC-7.2.7 hänvisar till.**

- **Pekaren flyttas inte.** Enligt specen ska en fråga som kommer under pekaren kräva att pekaren
  flyttas innan ett ja räknas. Den regeln finns inte i `idRules`. Raden har fast höjd, så frågan kan
  bara komma under en pekare som redan står i raden.
- **Låset kan komma efter frågan.** Det här har jag läst i koden, inte prövat.
  - Om sidan ber om låset strax före frågan, och webbläsaren svarar först när frågan står, låser
    `pointerlockchange` musen ändå.
  - Användaren kommer då inte åt knapparna förrän efter Escape.
  - Ett ja blir svårare, inte lättare. Men specen säger att ingen sida får ha musen låst medan en
    fråga står.
  - Rättning: släpp låset i `pointerlockchange` när `idr.asking()` är sant.

**5 (liten). Två saker som saknas.**

- Inget test visar att Brevs relä (`/_vy/brev/`) vägrar en enhet med ett webbcertifikat. Koden
  vägrar, eftersom `account()` prövar mot tjänstens nyckel och värd, men ett test skulle hålla det
  så.
- `unpair` bryr sig inte om filen gick att skriva.
  - En borttagen koppling kan då komma tillbaka efter en omstart, fast `koppla` sa "Borttagen".
  - Rättning: svara 500 när skrivningen misslyckas.

**6 (bra att veta).**

- **`koppla` i webbvisningen.** Sidan körs också där, med `identity`. Raden frågar, sedan får sidan
  `E_DENIED` på `webb-approve` och säger "Sajten svarar inte". Det är säkert men förvirrande. Låt
  visningen säga att sidan behöver VyberWeb.
- **Väntan på koden belastar adressen.** Medan koden visas frågar webbläsaren var tredje sekund, med
  två anrop varje gång. Det blir 40 av tjänstens 120 anrop i minuten per adress.
  - Tre webbläsare bakom samma adress, till exempel på en skola eller hos en operatör som delar
    IPv4-adresser, stänger ID-tjänsten för alla där i en minut.
  - Det gäller också inloggningen i VyberWeb.
- **Taket för väntande koder.** Alla väntande koder delar ett tak på 65 536.
  - Den som har drygt 200 adresser kan fylla det på fem minuter, och då får ingen en kod (503).
  - Det rör bara tillgängligheten.

## Inte prövat

- Hela `cargo test --workspace` och clippy för hela arbetsytan.
- Modulgrinden med `koppla`, konformansen med de tre nya guldbilderna och prestandagrinden.
- `koppla` i ett riktigt VyberWeb-fönster med en människa. Firefox, Edge och Safari.
- Railway med nyckeln satt. En webbläsare som står öppen i mer än ett dygn.
- Att reläet vägrar ett webbcertifikat är bara läst i koden, utan anrop.
- Låsluckan i fynd 4 är bara läst i koden, inte prövad i Chrome.

**Rekommendation.** Merge. Sätt `VY_WEBB_ISSUER_KEY` på www.vyber.se först när två saker är gjorda:

- fynd 1 är rättat, med ett test;
- ägaren har godtagit fynd 2, och minst texten i hotanalysen och raden om lösenordet i `koppla`
  finns på plats.

Fynd 3–5 kan tas i nästa PR. Fynd 6 behöver inget nu.
