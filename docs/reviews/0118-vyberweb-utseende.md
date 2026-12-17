# Granskning 0118 – PR #71, VyberWeb: landningssidan och fönstrets utseende

Granskat: `3fe6280` på grenen `vyberweb-utseende` (tre commits, diffen mot `8e09efe`),
anteckningen `docs/notes/vyberweb-utseende.md` och dess nio skärmbilder. Jag skrev inte koden.
Mina tester ligger i två filer. Sajtens tester ligger i `crates/vy-serve/src/review_0118.rs`: två är
gröna och ett är ignorerat (fynd 1). Fönstrets tester ligger i `crates/vy-cli/src/review_0118.rs`:
två är gröna och tre är ignorerade (fynd 2–4). Fönstrets tester står i vy-cli och inte i vy-shell,
liksom grenens egna, eftersom vy-shell bara har 7 118 tokens kvar.

**Dom.** Slå ihop när fynd 1 och 2 är rättade. Båda gäller text och kräver några rader. Fynd 3 och 4
kan komma senare. Säkerheten håller. Ingen sida kan härma klientens rader lättare än förut.
Genvägarna ger ingen auktoritet utöver en skriven adress. Sajten escapar allt den visar, och
policyn stoppar skript.

**Vad ändrades.** Sajten har fått en mörk förstasida med nedladdningsknapp, tre framlyfta sidor
och `Content-Security-Policy` på varje HTML-svar. Fönstrets rader är mörka. Den tomma fliken visar
en välkomst med ett fält som lämnar tangenterna till adressfältet och fyra genvägar till
`www.vyber.se`.

**Spec-id som berörs.** Ingen mening ändrad. Det som berörs är SPEC-9.6.1 och SPEC-11.3.8/-11.3.11
(raderna och frågan), SPEC-10.2.1 och SPEC-10.3.1 (genvägarna i trädet och Tab) samt SPEC-12.3.1
(taket). Ringen runt en genväg strider inte mot SPEC-10.3.3, som gäller en sidas noder.
`spec_trace.py` ger 297 av 297.

**Risk.** Låg. Fynd 1: sajten erbjuder Brev till alla utan att säga att det är ett prov. Fönstret
är bara sett huvudlöst. Ett riktigt Windows-fönster återstår, som anteckningen säger (punkt 6).

**Bevis** (felsökningsbygge, Linux).
- `vy-serve`: 59 + 12 tester är gröna, som anteckningen säger.
- `vy-shell`: 130 + 5 tester är gröna och 2 ignorerade, som förut.
- vy-cli:s fönstertester (Brev i fönstret, helskärm, identitet, granskningarna, förseglat och
  `shell_*`): 132 är gröna, två av dem mina. 10 är ignorerade: mina tre och sju som förut.
- `tests/review_0114` har 8 gröna och `review_0115` 10 gröna.
- De sex skalfallen i konformansen ger 0,000 %.
- Fynd 1:s test blev grönt när jag skrev om kortets rad på en kopia (sedan återställd).
- Fynd 2:s villkor håller på grenen `racet`. Där har `menu.rs` "Racet".
- Anteckningens påståenden stämmer. Jag har kontrollerat taket, kontrasten i raderna, de sex
  bilderna, CSP-huvudet och 684 punkter.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad.

## Frågorna

1. **Fönstret.**
   - Adressen och allt klienten frågar står i raderna, de översta 78 punkterna, där ingen sida
     ritar. En sida kan rita en kopia av de mörka raderna, den gula frågan eller välkomsten i sin
     egen yta. Det kunde den också med de ljusa raderna. De riktiga raderna står ändå överst och
     visar sidans adress.
   - Välkomsten finns bara i en tom flik, där ingen sida körs. Med en sida i fliken har layouten
     varken plattor eller fält. Klick på deras platser går till sidan, och ingenting öppnas
     (`..._a_page_is_never_an_empty_tab`).
   - Kanten mot sidan är en mörk linje. Mot en mörk sida syns gränsen sämre än förut, mot en vit
     sida bättre.
   - Genvägarna:
     - `open_shortcut` anropar `Shell::navigate` som Enter i adressfältet gör. Hämtning, signatur,
       nyckel och DNS prövas lika.
     - Sidan får varken något tryck (SPEC-G.2.2) eller någon beviljad capability.
     - Med TXT-posten får Arena och Brev `net` utan fråga, lika för en skriven adress (granskning
       0115).
   - Tangenter och skärmläsare:
     - I en sidas flik är Tab, Enter, Escape och Ctrl+L som förut. Tab i adressfältet gör
       ingenting.
     - I en tom flik lämnar Tab fältet för genvägarna. Det är nytt och avsett.
     - Skärmläsaren får plattorna som länkar med namn och adress. Fokus i adressfältet går före.
2. **Sajten.**
   - Namn, sammanfattning och värd är escapade, också i fönstret i hjälten och i en tom bilds
     begynnelsebokstav. Mitt test använde ett fientligt manifest och en fientlig värd.
   - Policyn har ingen `script-src`, så `default-src 'none'` stoppar alla skript.
   - Varje `src` på förstasidan, på en reservsida med och utan bild och på 404-sidan pekar på
     `/_previews/`, och servern svarar där med `image/png`. Ingenting bryts.
   - Ingenting laddas utifrån: ingen `<link>`, `@import` eller händelseattribut. Det enda `url(`
     är märkets egen gradient, `url(#vg)`.
   - Nedladdningen pekar rätt. Förhandsversionen `provbygge` i det publika repot har
     `VyberWeb-Windows-provbygge.zip` (28 MB, uppdaterad 17 december), som `windows-prov.yml`
     lägger upp.
3. **Tester och bilder.**
   - I `index_lists_packages` och `index_escapes_and_links` ändrades bara titeln, `h2` till `h3`
     och "Öppna i VyberWeb". Ingen kontroll togs bort, och CSP-kontroller tillkom.
   - Jag jämförde de sex `shell-*`-bilderna med main pixel för pixel. De skiljer sig bara i de
     översta 78 punkterna (156 punkter vid skala 2).
4. **Taket.** vy-shell med `SPEC.md` och `CLAUDE.md` har 392 882 tokens, mot 389 105 på main.
   Det ger 7 118 kvar, som författaren säger.
5. **Utseendet.**
   - All text i raderna, i välkomsten, i frågan, i sökfältet, på statusraden och i
     helskärmsraden når 4,5:1 (`..._the_rows_and_the_welcome_read_at_aa`). Lägst ligger de
     grå märkena, som "otillgänglig" och "Ctrl+L", med 4,83:1. De avstängda pilarna (2,71:1) är
     undantagna, som WCAG undantar inaktiva kontroller.
   - På sajten är den lägsta kontrasten 5,2:1.
   - Vid 480 punkter ryms allt, med plattorna två och två.
   - Märket är eget: ett V i en rundad fyrkant, ritat i koden. "GitHub" står bara som ord.
     Webbläsaren Vivaldi har också ett V som märke. VyberWebs är ingen kopia, men ägaren kan
     vilja veta det.

## Fynd

1. **Medel – sajten och fönstret erbjuder Brev som färdigt.**
   - "Prova först" och plattan i den tomma fliken erbjuder Brev till alla. Kortet säger
     "Nycklarna och texterna stannar i klienten".
   - `docs/brev/README.md` säger att protokollet inte är granskat av en kryptograf och att det ska
     granskas före en publik lansering (beslut 4). Där står också: "Inget här skyddar ett riktigt
     meddelande än".
   - En förstasida med nedladdningsknapp ligger nära en lansering.
   - Rättning: kortet säger att Brev är ett prov, till exempel "Ett prov: krypteringen är inte
     granskad än". Plattan kan säga "prov". Annars tas Brev bort ur `FEATURED`. Ägaren avgör om
     sidan är lanseringen.
   - Test: `..._the_front_page_says_that_brev_is_a_test`.
2. **Medel – Racets platta pekar på något som inte finns.**
   - Plattan "Racet – i Arenas meny" öppnar Arena. Racet finns bara på grenen `racet` och inte på
     main.
   - Provbygget byggs från main. Efter sammanslagningen ser alltså varje ny flik en platta för ett
     spel som inte finns, och två plattor öppnar samma adress.
   - Rättning: slå ihop `racet` först, eller vänta med plattan (anteckningens fråga 1).
   - Test: `..._every_tile_names_what_it_opens`.
3. **Lågt – i ett lågt fönster hamnar plattorna under kanten.**
   - Vid 683 × 384 punkter (en fjärdedel av en skärm på 1366 × 768) ligger Brev och Hopp helt
     under sidytans nederkant. Arena och Racet förlorar sina nedersta 2 punkter.
   - Vid 480 × 360 punkter ligger Brev och Hopp också under kanten, och Arena och Racet förlorar
     26 punkter.
   - Pekaren når inte plattorna under kanten. Tab ringar dem ändå, och Enter öppnar dem utan att
     de syns.
   - Rättning: en tätare layout när höjden inte räcker, eller att Tab bara går till plattor som
     syns.
   - Test: `..._every_shortcut_is_in_sight_in_a_low_window`.
4. **Lågt – den röda texten i kontopanelen.**
   - Panelens fel- och kontorad ritas med `RESTRICTED` (#C94A2B) på `SURFACE` (#F3F4F7). Det ger
     4,25:1, under AA för text på 12 punkter. Förut var det 3,91:1.
   - Anteckningens löfte gäller raderna och håller där.
   - Rättning: en mörkare röd för ljus yta. #B63E22 ger 5,2:1.
   - Test: `..._the_account_panel_reads_at_aa`.

**Rekommendation.** Slå ihop efter fynd 1 och 2.

## Efter granskningen

Koordinatorn rättade fynd 1 och 4 i commitet efter den här sidan.

- **Fynd 1.** Kortet för Brev på förstasidan säger nu att det är ett prov, att krypteringen inte är granskad än och att man inte ska skriva något hemligt. Testet är grönt.
- **Fynd 4.** Den röda texten i kontopanelen har färgen #B63E22 och läser i AA. Testet är grönt.
- **Fynd 2.** PR #71 slås ihop först efter Racet, så att plattan pekar på något som finns. Testet hålls till dess.
- **Fynd 3.** Rättat i grenens andra varv, när fönstret blev ljust (docs/notes/vyberweb-utseende.md): ett lågt fönster utelämnar raden under namnet och tangenterna, och alla genvägar syns. Testet är grönt.
