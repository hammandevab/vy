# Hotanalys: smedjan, figurer och platser ur ett recept

Skriven av figursmeden när koden var byggd och prövad lokalt, före den första körningen på nätet.
Smedjan lägger ingen ABI-import till och ändrar ingenting i klienten. Det nya är att sajten skickar
en text som en assistent skrivit till ett tredje program, och lägger det som kommer tillbaka i en sida.

## Vad

**Smedjan** är en egen tjänst på det privata nätet, skriven i Python i ett privat repo. Den tar ett
*recept*, en text i TOML om högst 32 KiB som beskriver en figur eller en plats, och svarar med
färdiga filer (former, bilder, rörelser), en bild att titta på, eller vilken rad som är fel och vad
man kan skriva i stället. Koden som gör filerna lämnar aldrig tjänsten.

**I `vy-serve`**: `smedja.rs` (adressen, nyckeln, kön, gränserna, guiden) och `mcp/forged.rs` (hur
det smidda läggs i en sidas filer). Två verktyg för assistenter: `vy_recipe_guide`, som bara läser,
och `vy_smith`. Det smidda läggs i ett **utkast**: ett jobb som ingen har byggt (`Drafts` i
`bygg.rs`), som `vy_build` kan börja från och `vy_publish` vägrar. Utan `VY_SMEDJA_URL` och
`VY_SMEDJA_KEY` är smedjan av, och verktygen finns inte i listan. Inget av det finns på webben utanför
kopplingen för assistenter.

Det nya som kommer in: ett recept från en assistent, och ett svar från smedjan med upp till 8 MiB
filer. Det nya som går ut: receptet och smedjans nyckel, till smedjan.

## Vem kan missbruka

1. **Den som når smedjan utan att vara sajten**: vill smida gratis, eller läsa guiden.
2. **Ett konto som vill hålla smedjan**: många recept, stora recept, recept som tar lång tid.
3. **Ett annat konto**: vill se någon annans recept, bild eller utkast.
4. **En smedja som ljuger**: den är övertagen, eller har ett fel, och svarar med sökvägar ut ur
   sidan, kod i ett namn eller stora svar.
5. **Den som skriver ett recept för att komma åt smedjan**: sökvägar, kod, jättelika tal och listor.
6. **Texten i svaren**: instruktioner som en assistent läser och lyder.
7. **Loggen och felen**: nyckeln, adressen eller någons recept.
8. **Den som smider något som inte är deras**: en annans figur, eller en verklig människa.

## Hur begränsas det

1. **Nyckeln.** Varje fråga utom "lever du" kräver `Authorization: Bearer` med en nyckel på minst 32
   tecken, som jämförs på en tid som inte beror av hur fel den är. Tjänsten har ingen publik domän, och
   sajten når den bara med `http://` på det privata nätet. Nyckeln tas bara ur miljön, aldrig ur en
   flagga, och skrivs inte ens av `{:?}`. En av de två variablerna utan den andra räknas som ingen.
2. **Gränserna**, samma tal som för byggen och räknade för sig: ett recept åt gången per konto, 20 i
   timmen och 100 om dygnet, prov medräknade; högst åtta väntar av alla konton; högst 32 KiB. Smedjan
   har egna: ett jobb åt gången, 150 sekunder för ett prov och 15 minuter för resten, 4 GiB minne, 8 MiB
   filer, fyra i kön. Receptets egna tal har tak i smedjan innan något räknas (så många träd, så stor
   plats, så många trianglar). Smedjan har en egen tråd i `vy-serve`, så ett långt recept håller inget
   bygge. Ett konto har högst fyra utkast i minnet; ett till, och dess äldsta glöms.
3. **Ett smide och ett utkast är kontots.** Ett annat konto får "no such job", som för byggen, och allt
   glöms efter en halvtimme. Smedjan får aldrig veta vems receptet är.
4. **Smedjans ord prövas.** Ett svar är högst 16 MiB och läses som data. Varje sökväg måste vara en av
   de sökvägar en sida får ha, under `res/`, och får inte vara en som sidan redan har; antal, mediatyp
   och mått har gränser; bilden måste börja som en PNG. Det som skrivs in i sidans källkod
   (`src/forged.rs`) är namn av a till z och siffror och ändliga tal, prövade tecken för tecken, och
   nummer som sajten själv räknat ut. Undantaget är `klipp`, en bit källkod för figurer med svärd: den
   skrivs som den är. En övertagen smedja kan alltså lägga kod i en sida, men den koden har inte mer
   makt än det assistenten själv skriver: den byggs i byggtjänstens sandlåda och körs i klientens.
   `res/forged.json`, som har varit i assistentens händer, prövas på samma sätt när den läses igen.
5. **Ett recept är bara data.** Smedjan läser det med en TOML-läsare och jämför varje ord med en lista
   över vad som finns; det finns inget ord för en fil, en adress eller kod, och ett namn är a till z.
   Jobbet körs i en egen process med en egen användare, en tom miljö (nyckeln finns inte där), tak för
   minne, processortid och filer, inget nät där kärnan tillåter det, och en egen mapp som tas bort. Det
   jobbet säger att det gjort prövas igen av tjänsten, och en länk följs aldrig.
6. **Texten.** Guiden är smedjans egen text. Ett fel citerar kontots eget recept, på en rad och högst 600
   tecken. Inget svar har någon annans text.
7. **Loggen.** `vy-serve` loggar som förut: metoden, sökvägen, status och längd. Smedjan loggar sökväg,
   svar och tid. Svarar smedjan inte får assistenten veta just det och inget om var den finns, och vid
   start sägs varken adressen eller nyckeln.
8. **Hyllan.** Smedjan kan bara sätta ihop det som finns på dess egen hylla; ett ansikte kan inte göras
   likt någon, och guiden säger att det man smider ska vara ens eget. En sida går att spärra som förut.

Det som inte begränsas: ett konto kan smida 20 gånger i timmen och hålla smedjan en stor del av den,
för den gör en sak åt gången; andra får då varannan tur. Ett anrop som väntar på smedjan räknas bland
de sexton som sajten har åt gången, precis som ett som väntar på ett bygge.

## Test som bevisar begränsningen

Alla gröna i `cargo test -p vy-serve`; inget är markerat `#[ignore]`.

1. **Nyckeln** (`tests/mcp.rs`, `a_smithy_that_does_not_know_the_site_forges_nothing`): med fel nyckel
   smids inget, och svaret har varken nyckeln eller adressen; utan smedja finns inte verktygen.
   `smedja::tests::the_smithy_is_off_without_an_address_and_a_key`: korta nycklar, `https://`, en sökväg
   och ett lösenord i adressen vägras; nyckeln syns inte i `{:?}`.
2. **Gränserna** (`smedja::tests::the_limits_of_forging`): ett åt gången, 20 i timmen, 100 om dygnet,
   åtta i kön, 32 KiB. `bygg::tests::a_draft_is_kept_and_never_published`: fyra utkast per konto, och ett
   annat kontos blir kvar.
3. **Kontots eget** (`smedja::tests::a_forging_is_its_accounts_and_is_forgotten`, och `a_recipe_becomes_a_page`):
   ett annat konto kan inte vänta på, läsa, bygga av, smida i eller publicera utkastet.
4. **En smedja som ljuger** (`mcp::forged::tests::what_does_not_hold_is_never_written` och
   `smedja::tests::an_answer_is_tried_before_it_is_used`): `../`, `/etc/passwd`, `manifest.json`, citattecken
   i namn, tal utan slut, en lista som ändrats, ett manifest som inte är ett.
5. **Receptet**: smedjans egna prov, i dess eget repo: TOML med jättelistor och djup, negativa mått, NaN,
   tusen plagg, sökvägar i namn, ett jobb som inte slutar, ett som lägger en länk i stället för en fil.
6. **Texten** (`an_answer_is_tried_before_it_is_used`): en radbrytning i ett fel blir ett mellanslag, och ett
   långt fel kortas.
7. **Loggen** (`nothing_of_a_token_or_a_code_is_logged`): binären med sin logg; varken smedjans nyckel,
   adress eller receptet i den.

Inte prövat här: smedjan på sajtens privata nät, och `Dockerfile` för den (det fanns ingen Docker på
maskinen där den skrevs).
