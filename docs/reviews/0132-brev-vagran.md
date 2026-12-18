# Granskning 0132 – brev-vagran: Brev säger när ett Vy-ID inte hör hit

Granskat: `9f8b80f` på grenen `brev-vagran`, ovanpå `aed8fff` (origin/main). Jag skrev inte koden.

**Vad ändrades.** När Vy-ID-certifikatet inte är signerat av sajtens egen ID-tjänst svarar reläet
nu 403 "not an account of this ID service" i stället för "refused". Sidan Brev känner igen det
svaret och "the account's certificate has run out", och visar "Ditt Vy-ID fungerar inte här" med
vad man ska göra. Den försöker inte igen av sig själv, bara när användaren trycker.

**Spec-id som berörs.** Inga ändrade. Fynd 1 handlar om SPEC-J.2.1 (en utloggning tar tillbaka
`messaging`).

**Risk.** Liten för säkerheten (se Hotbild). Risken är att användaren gör det sidan säger och ändå
inte kommer vidare (fynd 1).

**Fynd.**

1. **Blockerar.** Sidan säger "Logga ut …, logga in … och tryck Försök igen", men efter
   utloggningen finns knappen inte längre. En utloggning tar tillbaka `messaging` från varje sida
   (SPEC-J.2.1: `msg_logged_out` → `refresh_messaging` → `CAPABILITY` med granted 0). Då går sidan
   till `Phase::Revoked`, som visar "Brev är avstängt" utan någon knapp. Efter inloggningen händer
   ingenting: sidan bryr sig inte om granted 1, och för ett nytt konto kommer ingen händelse alls.
   Användaren måste ladda om sidan, och det säger ingen text. Jag prövade det med ett tillfälligt
   test som inte är incheckat: först NotHere, sedan granted 0 och granted 1. Fasen blev `Revoked`,
   knappen fanns inte i trädet och ett tryck gjorde ingenting. Rättning: låt
   `Capability { granted: false }` lämna `Phase::NotHere` som den är (sidan har ingen enhet och inga
   brev att ta tillbaka), och lägg till ett test för det. Prova sedan vägen en gång i fönstret. Det
   minsta som går att göra är att texten säger "ladda om sidan" i stället för "tryck Försök igen".
2. **Bör, sällsynt.** Ett tryck i NotHere går genom `resume()`. Har sidan redan varit registrerad
   (vägen över "Brev används på en annan enhet") hämtar den då med den gamla enheten i stället för
   att publicera på nytt. Ett tillfälligt test visade att trycket gav `msg_device` op 2 (bevis), inte
   op 1. Med ett annat konto svarar `fetch` 403 och sidan hamnar i "Ingen kontakt" igen. Rättning:
   `Phase::NotHere(_) => self.connect()` i `press_card`, så att varje försök börjar med en ny fråga.
3. **Liten, text.** "Intyget för ditt Vy-ID har gått ut": i Vy är ett intyg det som en sida ber om
   (bilaga G, `modules/intyg`), och klientens egen rad säger "certifikat"
   (`vy-id/src/wallet.rs`). Skriv "Certifikatet …".
4. **Liten, text.** "logga in eller skapa ett konto här": klientens inloggning fyller i den
   ID-tjänst som användes senast, och det är troligen just den andra tjänsten. Sidan vet vilken sajt
   den hör till (`origin()`), så texten kan säga "hos www.vyber.se". I övrigt påstår texten inte mer
   än sidan vet. Den nämner båda möjliga orsakerna, och varken reläet eller sidan kan skilja dem åt.
5. **Liten, test.** Testets kommentar säger att andra nej fortfarande ger "Ingen kontakt", men
   testet prövar inte det. Inget test prövar heller att ett vanligt "refused" fortfarande får sitt
   enda nya försök. Jag prövade det tillfälligt, och det håller: första 403 ger en ny fråga, andra
   ger `Offline`. Lägg de raderna i testet.
6. **Liten, dokument.** Raden `device` i reläets tabell i `docs/brev/README.md` säger inte vad
   reläet svarar. Orden är nu en överenskommelse mellan reläet och sidan, så de bör stå där. De två
   nya testerna bör också stå i testtabellen.

**Hotbild.** Oförändrad. `register` tar först frågan (rad 706), prövar sedan publiceringens signatur
(712) och kontrollerar certifikatet sist (715). Det särskilda svaret får alltså bara den som har en
färsk fråga och en riktig publicering, men den kan vem som helst skapa med egna nycklar. Därför
skyddar ordningen inget i sig. Svaret säger bara om certifikatet går att verifiera med ID-tjänstens
publika nyckel (`/.well-known/vy-id`), och det kan vem som helst räkna ut själv. `account()` slår
inte upp något bland kontona, så svaret avslöjar inte om ett konto finns. Det gör `keys` redan med
404 "no such account", och "has run out" har alltid kommit efter samma kontroll. En utomstående får
inte veta något nytt.

**Bevis.** Grindarna är gröna: `cargo fmt --all --check` (roten och `modules/brev`),
`cargo test --workspace` i `modules/brev` (25 gröna, 2 ignorerade), wasm32-clippy för
`modules/brev`, `cargo test -p vy-serve --lib brev` (19 gröna) och
`cargo clippy -p vy-serve --all-targets -- -D warnings`. Relätestet använder två ID-tjänster med
samma värd men olika nycklar. Det är just ägarens troliga fall: ett konto skapat innan `/data`
fanns, då tjänsten fick en ny nyckel. Sidan och reläet byggs in i samma Docker-bild och kommer alltså
ut samtidigt. Ser ägaren fortfarande "Ingen kontakt" efteråt beror felet på något annat än kontot.

**Nya beroenden.** Inga.

**Rekommendation.** Merge efter fynd 1. Fynd 2–6 tas gärna i samma commit.

## Efter rättningen

Granskat: `980259b` ("brev: sidan efter granskning 0132"). Alla sex fynden är rättade.

1. **Rättat.** När `messaging` tas tillbaka står sidan kvar i NotHere, och texterna slutar med "och
   ladda sedan om sidan". Jag körde mitt tillfälliga test igen (403, utloggning, inloggning): sidan
   står kvar i NotHere, "Försök igen" finns i trädet, och ett tryck ger en ny fråga och
   `msg_device` op 1. Klienten ger `E_GESTURE` när frågan om `messaging` är öppen, och då visar
   sidan "Anslut till Brev" (`vy-runtime`, `host.rs`). Knappen fungerar alltså också, och omladdning
   är inte det enda sättet. En sida som redan är ansluten blir fortfarande "Brev är avstängt".
2. **Rättat.** Ett tryck går till `connect()`. Vägen över "Brev används på en annan enhet" ger nu
   op 1, alltså en ny publicering.
3. **Rättat.** "Certifikatet för ditt Vy-ID har gått ut."
4. **Rättat.** Texten nämner sajten två gånger: "konton hos www.vyber.se" och "med ID-tjänsten
   www.vyber.se". Namnet tas ur `origin()` när kortet ritas. I testet blev det `brev.exempel.test`,
   utan `https://` och utan snedstreck.
5. **Rättat.** Testet prövar nu indragningen och ett vanligt "refused": först ett nytt försök, sedan
   `Offline`.
6. **Rättat.** Raden `device` nämner de två svaren, och de två testerna står i testtabellen.

Grindarna är gröna: `cargo fmt --all --check` (roten och `modules/brev`), `cargo test --workspace`
i `modules/brev` (25 gröna, 2 ignorerade) och wasm32-clippy. `980259b` rör inget i `vy-serve`, så
körningarna av `vy-serve` ovan gäller fortfarande. Mina tillfälliga tester är borttagna.

**Rekommendation.** Merge.
