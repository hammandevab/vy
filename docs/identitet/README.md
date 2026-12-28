# Vy-ID: vem som sitter vid klienten

Du loggar in en gång, i Vy-klienten. Sedan kan varje Vy-sida du säger ja till få veta vem du är, och
sidans server kan kontrollera det själv. Förebilden är en kryptoplånbok: klienten håller en hemlig
nyckel åt dig, och en sida får aldrig se den.

Det här dokumentet beskriver hela tanken och vad som är byggt. Hoten och testerna som håller dem
borta står i `docs/reviews/hotanalys-identitet.md`.

## Läget

| Steg | Vad | Läge |
| --- | --- | --- |
| 1 | Konton, nycklar och ID-tjänsten på servern (`crates/vy-id`, `/_vy/id/` i `vy-serve`, `vy-cli id`) | **byggt** |
| 2 | Att en sida får fråga vem du är (ABI 1.4, SPEC bilaga G): importen, SDK:t, manifestet, den huvudlösa klienten och referenssidan `modules/intyg` | **byggt, fryst** (släpps med v0.7.0) |
| 2 | Inloggningen i klienten med fönster, och frågan till dig i klientens egen yta | **byggt** |
| 2 | Att en sidas server prövar intyget och sparar något under kontot: `/_vy/keep/` i `vy-serve`, och Arenas inställningar och tangenter där | **byggt** |
| 2 | Att rummen vet vem en spelare är | nästa |
| 3 | Säkrare inloggning än lösenord, till exempel BankID, och att godkänna en åtgärd i klientens egen ruta | senare |

Steg 1 ändrar ingenting i klienten eller ABI:t. Steg 2 gör det, och är delat i två: först det en
sida ser (`id_sign`, byggt och prövat utan fönster), sedan det du ser (inloggningen och frågan).
Ägaren sade ja till att frysa bilaga G den 10 december (`docs/notes/frysning-1.4.md`); den första
klient som släpps med den är v0.7.0.

## I klienten

- **Knappen "Vy-ID"** står till höger om adressfältet. Den säger "logga in" eller vem som är
  inloggad. Ett klick öppnar inloggningen överst i fönstret, där flikarna och adressen annars
  står: ID-tjänst, namn, lösenord, "Logga in" och "Skapa konto"; eller vem du är och
  "Logga ut".
- **När en sida frågar vem du är** blir klientens egen rad, den där adressen står, gul och ställer
  frågan. Där kan ingen sida rita, och där står allt Vy frågar dig: en fråga som står någon
  annanstans är inte Vys. Frågan säger vilken sajt som frågar. Ett namn som är för långt visas med sitt slut, från en punkt i
  namnet: `….annan.test`. Är du inloggad säger frågan vad sajten får veta: ditt namn, ditt
  kontonummer och din ID-tjänst. Svaren är "Tillåt" och "Neka". Är du inte inloggad är svaren "Logga in" och
  "Nej": du kan alltså säga nej utan att ha något Vy-ID, och sidan ser ingen skillnad. Loggar du
  in får du sedan frågan om just den sidan. Att logga in är inte att säga ja.
- **Ett tryck, en fråga.** Sidan får bara fråga direkt efter att du tryckt i den, och samma tryck
  räcker inte till en fråga till. Ett ja räknas först när frågan har synts en stund (0,7 s). Om
  frågan dyker upp rakt under pekaren måste du dessutom röra pekaren innan ett ja räknas: ett
  klick som var på väg till något annat är inget ja.
  Medan du skriver en adress är frågan undanställd, och den räknas som ny när den kommer
  tillbaka.
- **Ett ja eller nej sparas för sajten.** Ett ja gäller dessutom bara det konto du var inloggad
  med. `identity` i adressfältet lyser när sidan har fått veta vem du är. Ett klick på den tar
  tillbaka det, och sidan får då fråga igen. Har du sagt nej och ångrar dig: klicka på
  `identity`, så ställer klienten frågan igen.
- **Loggar du ut** tas `identity` tillbaka från varje sida, varje ja glöms, och filen med din
  identitet skrivs över och tas bort.
- **Identiteten** ligger i filen `identity` i klientens datakatalog, läsbar bara för dig. Det är
  samma fil som `vy-cli id --file` skriver. **Den som har filen är du**: lösenordet behövs inte
  för att använda den.
- **Inloggningen öppnas bara från klientens rad:** från frågan där, eller från knappen
  "Vy-ID". Den tar då hela klientens övre del, där flikarna och adressen annars står: ID-tjänst,
  namn och lösenord i en rad, med knapparna ovanför. **Lösenordet skrivs bara där.** Ingen sida
  kan rita där, så ett lösenordsfält nere i en sida är aldrig Vys.
- **Lösenordet** sparas aldrig. Medan inloggningen är öppen får ingen sida några tangenter
  eller klick: stäng den ("Avbryt" eller Esc) för att komma tillbaka till sidan.
- **ID-tjänsten** som står ifylld är den du själv valde förra gången, och annars VyberWebs egen,
  www.vyber.se, dit startsidans rutor leder. Aldrig sajten du råkar titta på. Tjänsten står först
  i rutan, och du kan skriva en annan.

## Tanken på en minut

Tre parter:

- **Klienten** håller din identitet: en nyckel som bara finns hos dig. Med den signerar klienten ett
  intyg varje gång en sida du godkänt frågar vem du är.
- **ID-tjänsten** håller ditt konto: ditt namn, och nyckeln inlåst under ditt lösenord, så att du kan
  logga in från en annan dator. Tjänsten går också i god för att nyckeln hör till kontot, med ett
  certifikat som den signerar. Tjänsten ser aldrig ditt lösenord och kan inte låsa upp nyckeln.
- **Sidans server** vill veta vem du är. Den skickar en slumpad fråga, får tillbaka ett intyg och
  kontrollerar två signaturer. Den behöver ingen hemlighet och ringer ingen.

Ingen sida ser lösenordet eller nyckeln. Ett intyg gäller bara för den sajt och den fråga det
gjordes för, så det går inte att ta med sig till en annan sajt eller använda en gång till.

## Var räknas saker?

I Vy ligger sanningen på servern. Sidan i klienten visar och tar emot tryck.

- **Ett spel som Arena** räknar redan allt på servern (`docs/multiplayer/README.md`). Klienten
  gissar bara lite i förväg för att det ska kännas snabbt, och servern har sista ordet.
- **En bank** gör likadant utan gissningen: sidan skickar "för över 100 kr till X", servern avgör,
  och sidan visar svaret.

Servern behöver inte skicka färdiga bilder. Det räcker att den skickar *vad som ska visas*. Det
viktiga är tre saker: servern litar aldrig på vad en sida påstår, förbindelsen är krypterad (alla
`vy://`-sidor hämtas över HTTPS, SPEC-7.1.3), och servern vet vem den talar med. Det sista är vad
Vy-ID ger. För en bank kommer steg 3 till: du godkänner själva åtgärden i klientens egen ruta, som
sidan inte kan rita över, och klienten signerar just den texten.

## Så går det till

**Skapa konto** (i klienten):

1. Du väljer namn och lösenord.
2. Klienten gör en ny nyckel, din identitet.
3. Klienten räknar fram två saker ur lösenordet med Argon2id, en långsam räkning som gör det dyrt
   att gissa: en inloggningsnyckel och en låsnyckel. Hur tung räkningen ska vara säger tjänsten,
   och den är lika tung för alla konton. Klienten går bara med på en räkning som varken är för
   lätt (då vore lösenordet billigt att gissa) eller orimligt tung.
4. Klienten låser identiteten med låsnyckeln och skickar till tjänsten: namnet, den *publika* halvan
   av inloggningsnyckeln, den *publika* halvan av identiteten och den låsta identiteten.
5. Tjänsten ger kontot ett nummer, som den själv slumpar, och svarar med ett certifikat: "kontot
   heter så här, har det här numret och den här nyckeln", signerat.

**Logga in från en annan dator:**

1. Du skriver namn och lösenord. Klienten frågar tjänsten hur just ditt lösenord ska räknas om.
2. Klienten räknar fram samma två nycklar och bevisar med inloggningsnyckeln att lösenordet var
   rätt, utan att skicka det.
3. Tjänsten lämnar ut den låsta identiteten. Klienten låser upp den med låsnyckeln.

**En sida frågar vem du är** (steg 2):

1. Sidans server hittar på en fråga: slumpade byte som den minns.
2. Klienten frågar dig första gången: "Får sidan veta vem du är?".
3. Klienten signerar sidans adress och frågan med din identitet och lägger till certifikatet. Det är
   intyget.
4. Sidans server kontrollerar att certifikatet är tjänstens, att det inte har gått ut, och att
   identiteten har signerat just den här sajtens adress och just den frågan.

## Vad tjänsten sparar

Per konto: namnet, kontots nummer, hur lösenordet räknas om (ett salt och Argon2id:s tre tal), två
publika nycklar och den låsta identiteten. Det ligger i `accounts.log` i tjänstens katalog, en rad
per konto. Bredvid ligger `issuer.key`, tjänstens egen nyckel, som den signerar certifikat med, och
`lock`, en tom fil som tjänsten håller låst så länge den kör: två tjänster på samma katalog skulle
skriva över varandras konton, så den andra startar inte. `passkeys` håller den publika halvan av
kontonas passnycklar; det finns ingenting i den som loggar in någon.

Den som stjäl **kontofilen** kan inte logga in som någon. Den kan börja gissa lösenord, och varje
gissning kostar då 64 MiB minne och tre varv Argon2id. Därför är ett långt lösenord viktigt: minst
tio tecken krävs, och en fras är bäst.

Den som stjäl **`issuer.key`** kan däremot skriva ett certifikat för vilket namn som helst, och en
sidas server tror på det. Den filen är tjänstens hela trovärdighet. Den ska aldrig in i repot eller
en logg, och den som misstänker att den läckt byter nyckel (det ingår i steg 2).

**Glömt lösenord går inte att återställa i steg 1.** Identiteten är låst under lösenordet och ingen
annan kan öppna den, som i en plånbok. I steg 3 kan ett konto som är knutet till BankID få en ny
nyckel i stället: kontots nummer är detsamma, och det är numret som sidor känner dig på.

## Regler

- **Namn:** 3–20 tecken av `a`–`z`, `0`–`9` och `_`, det första en bokstav. Inga versaler och inga
  tecken utanför dem, så att ett namn har en enda stavning. Tecken som liknar varandra finns kvar
  (`l` och `1`, `o` och `0`, `rn` och `m`): två olika namn kan se lika ut.
- **Lösenord:** minst 10 tecken, och inte samma som namnet. Det är klienten som kontrollerar det:
  tjänsten får aldrig se lösenordet och kan inte veta hur långt det är.
- **Certifikat:** gäller i sju dagar. Klienten förnyar det med identiteten, utan lösenord.
- **Fel lösenord:** fyra försök är fria. Efter det femte måste namnet vänta 30 sekunder, och varje
  nytt fel dubblar väntan, högst en timme. Felen räknas i kontot självt, så ingen kan få dem glömda
  genom att gissa på andra namn. Den som redan är inloggad märker ingenting, för ett certifikat
  förnyas med nyckeln.
- **Ta bort konto:** allt utom namnet och kontots nummer försvinner från tjänsten. Båda förblir
  upptagna, så att ingen annan kan bli du.
- **Adresser:** högst 600 anrop i minuten och 40 nya konton om dygnet från en adress. Ett helt
  IPv6-nät (de första 64 bitarna) räknas som en adress.

## För den som bygger en sidas server

En server behöver en enda funktion och ID-tjänstens publika nyckel:

```rust
let who = vy_id::verify_assertion(
    &assertion,                 // det sidan skickade
    "vy://spel.example",        // serverns egen sajt, aldrig något ur begäran
    &challenge,                 // frågan servern själv gjorde och nu tar en enda gång
    now_in_seconds,
    &[vy_id::Issuer { host: "id.example", key: issuer_key }],
)?;
// who.issuer och who.uid tillsammans är kontot: det servern sparar saker under.
// who.name är namnet att visa.
```

Fyra saker är serverns ansvar: frågan ska vara färsk och slumpad, den ska användas en gång,
adressen ska vara serverns egen och inte tas ur en begäran, och det som sparas om en person ska
sparas under **tjänsten och numret tillsammans**. Numret är bara unikt hos den tjänst som gav det:
en server som litar på två tjänster och sparar under numret ensamt låter ett konto hos den ena bli
ett konto hos den andra.

En tjänst som byter nyckel har två under en tid. Ge då `verify_assertion` båda, med samma värdnamn:
ett certifikat från någon av dem duger.

En sida utan egen server kan låta ID-tjänsten svara, när sidan ligger på samma sajt: `nonce` ger en
fråga och `check` säger vem intyget är från.

## I webbläsaren

En webbläsare loggar in på **en** sida: `/logga-in` på sajten som har kontona. `/konto` på samma sajt
visar vad kontot har. Webbvisningens knapp "Logga in" går dit och kommer tillbaka till sidan man var på.
Inget lösenord till Vy-ID skrivs någonsin i en webbläsare. Det finns två vägar in (SPEC-7.2.11):

- **En passnyckel**: ansiktet, fingret eller kodlåset. Den som är ny väljer ett namn och får en på ett par
  sekunder, utan e-post och utan VyberWeb. Nyckeln ligger i telefonen eller datorn och fungerar bara på den
  sajtens adress, så den går inte att lura av någon på en sida som ser likadan ut.
- **En kod som godkänns i VyberWeb**, på sidan `koppla`, för den som redan har ett konto där. Kontot kan
  sedan få en passnyckel på `/konto`.

Det som passnyckeln öppnar är webbläsaren, inte identiteten: webbläsaren har en egen nyckel som inte går
att läsa ut, och får ett certifikat för ett dygn i taget i högst 30 dagar.

**I programmet VyberWeb** tas ett sådant konto in med en kod (SPEC-7.2.14): `/konto` visar `ada_l+K7QM2RTX`,
som skrivs som namn i VyberWeb, och där väljer man ett lösenord. Kontot är detsamma och har sedan båda
vägarna in. Samma väg byter ett lösenord som är glömt eller som någon annan har: kontot får då en ny
identitet, den förra gäller inte, och alla andra webbläsare loggas ut. Till det krävs en passnyckel som har
funnits på kontot i ett dygn. Den som har fått en webbläsare godkänd, eller lånar en, kan alltså inte ta kontot.

**Tills dess öppnas ett konto från en webbläsare bara med sina passnycklar.** Försvinner den enda går det inte
att öppna igen. Därför ber `/konto` om en till på en annan enhet. (De flesta telefoner och webbläsare sparar passnyckeln i
användarens konto hos Google, Apple eller Microsoft, så att den följer med till nästa telefon.)

### En inloggning, alla sajter

En sajt som tar en annan tjänsts konton skickar webbläsaren till tjänstens `/logga-in`. Är man inloggad
där frågar den en gång om sajten ska få veta vem man är; sedan går det av sig självt, och ingen skriver
något (SPEC-7.2.12). Tillbaka följer ett *pass*: tjänstens signatur för den sajten, den webbläsaren och
två minuter. Sajten prövar det själv, med nyckeln den har, och ringer ingen.

**Den som gör en sajt gör ingenting för det.** `vy-dev host`, som sajtmallen använder, tar kontona hos
`www.vyber.se` av sig själv. `VY_ID_TRUST` byter tjänst, och `VY_ID_TRUST=nej` stänger av. Utan volym kan
folk logga in, men sidorna sparar inget åt dem på sajten, och de loggas ut när sajten startar om.

Vad som händer när någon försöker lura det står i `docs/reviews/hotanalys-inloggning.md`.

## Det en sida sparar

En sajt som är en ID-tjänst sparar också lite åt sina sidor under varje konto, så att det följer
kontot från klient till klient: Arena sparar inställningarna och tangenterna där. Klientens egen
lagring (`state_put`) gäller per origin och dator, och en ny klient börjar med den tom.

1. Sidan ber om en fråga: `POST /_vy/id/nonce` (tabellen nedan).
2. Sidan ber klienten signera den (`id::sign`). Första gången på sajten frågar klienten användaren,
   i sin egen rad, och bara direkt efter ett tryck i sidan; Arena ber om det först efter ett tryck i
   sin meny med fri mus, aldrig med trycket som går in i ett rum eller mitt i spelet. Har användaren
   sagt ja signerar klienten sedan utan att fråga, också vid nästa besök. Har användaren sagt nej
   frågar sidan inte igen.
3. `POST /_vy/keep/<sida>/open` med versionen 1, frågan och intyget. Servern prövar intyget med
   sin egen `check` (frågan tas en gång, origin är sajtens egen) och svarar med versionen, en
   biljett på 32 slumpade byte och det som är sparat, med längden i två byte först (little-endian).
   Arena tar upp det servern har, utom det spelaren ändrat i klienten sedan sidan började: det
   behåller sidan, inställning för inställning och tangent för tangent, och sparar det på servern.
4. `POST /_vy/keep/<sida>/save` med versionen, biljetten och högst 991 byte sparar dem i stället
   för det som fanns. Högst en gång i halvsekunden per biljett.
5. Det som är större, högst 32 KiB, skickas i delar: `POST /_vy/keep/<sida>/part` med versionen,
   biljetten, delens nummer från noll, hur många de är (en byte var) och högst 989 byte. Delarna
   kommer i ordning, och den sista sparar helheten. Fram till dess är inget ändrat. Svaren:

   | Status | Vad det betyder | Vad sidan gör |
   | --- | --- | --- |
   | 200 | delen är mottagen; efter den sista är allt sparat | nästa del |
   | 409 | delen följer inte på den förra | börjar om från noll |
   | 412 | en annan biljett för kontot har sparat sedan den här öppnades | öppnar en ny, ser vad som finns och avgör |
   | 413 | för stort | ger upp |
   | 429 | för tätt | väntar en halv sekund |
   | 503, 507 | servern har inte plats just nu, eller inte alls | försöker senare |

   Ett konto har en försändelse i taget, från vilken biljett den än kommer. Den som är på väg får bli
   klar, och en annan får 429 så länge. En som ingen har fortsatt på fem sekunder, eller som tagit en
   halv minut, glöms.

   `save` frågar inte om någon annan har sparat: den sista gäller. Den som sparar noll byte får det
   sparade borttaget.

Det sparade ligger i `keep/<sida>/<kontonummer>` i tjänstens katalog, på Railway alltså på
volymen, en fil per konto och sida (hela block på disken, oftast 4 KiB styck). Bara sidor som sajten själv
har får något sparat. Sidans namn är en plats, inte en vägg: sajtens sidor har samma origin, och ett
intyg en av dem fått öppnar en annan sidas förvaring på samma sajt, som klientens egen lagring också
gäller per origin. En biljett gäller tolv timmar och glöms när servern startar om; sidan öppnar då en
ny, utan att fråga användaren. Ett konto har högst fyra biljetter per sida: en ny tar platsen av den
som går ut först. Tas kontot bort försvinner det sparade och kontots biljetter med det.

Vad som kan gå fel och vad som hindrar det:

- **Någon annan läser eller skriver mitt.** Biljetten fås bara med ett intyg för just den här
  sajten och en färsk fråga från den, och filen väljs av kontonumret i det prövade
  certifikatet, aldrig av något i begäran. Biljetten är slumpad och visas aldrig i en logg.
- **En annan sajt använder mitt intyg.** Intyget gäller sajtens origin och en fråga som bara den
  här tjänsten har gjort, en gång (SPEC-G.2.4).
- **Någon fyller disken.** En fil per konto och sida, högst 32 KiB, och bara sidor som finns.
  Konton kan bara skapas i den takt tjänsten tillåter (tio om dygnet från en adress). Hela sajten
  sparar högst 256 MiB; sedan får ingen ny fil plats, och loggen säger det en gång. De som finns
  kan sparas om så länge de inte kräver fler block.
- **Någon fyller minnet med halva försändelser.** Ett konto har en i taget, bara det som har kommit
  räknas, högst 32 MiB väntar på en gång, och en som stannat i fem sekunder lämnar plats.
- **Två klienter skriver över varandra.** Den som sparar i delar får 412 när en annan har sparat
  sedan den öppnade, och skriver då inget. Från prövningen tills filen är på plats håller servern ett
  lås, så att två som sparar samtidigt aldrig båda får höra att det gick.
- **Ett konto tar alla biljetter.** Högst fyra per konto och sida; en ny tar platsen av kontots
  äldsta (granskning 0083, fynd 4).
- **Någon tar slut på minnet.** Högst 10 000 biljetter på en gång: är de så många glöms de som
  gått ut, och finns ingen sådan den som går ut först.
- **Ett borttaget konto finns kvar.** När tjänsten tagit bort ett konto tar servern bort det sidor
  sparat under det och kontots biljetter (granskning 0083, fynd 3).

## Konton från en annan tjänst

En sajt behöver inte ha egna konton för att spara åt sina besökare. Den kan ta konton från en
ID-tjänst som finns, så att den som har ett Vy-ID på till exempel `www.vyber.se` använder det:

```sh
VY_ID_TRUST="www.vyber.se dac89a93feb5b5965d3e0c5d9629d3b85f88605f68eeb579fdd3ee1c7417f581"
```

Det är raden på tjänstens `/.well-known/vy-id`. Den skrivs in en gång av den som driver sajten och
hämtas aldrig över nätet: annars avgjorde svaret på vägen vem alla är. Variabeln läses av `vy-serve`
(med `--id-dir`) och av `vy-dev host`, som sparar i `vy/id` på volymen (`docs/RAILWAY.md`) och tar
`www.vyber.se` när ingenting är sagt.

Så här blir det:

- **Intygen prövas på sajten.** De är signerade av den andra tjänsten, för den här sajtens adress
  och över en fråga som sajten själv gjorde. Sajten ringer ingen.
- **Kontot får ett annat nummer här**, räknat ur tjänstens värd och numret där tillsammans
  (`vy_id::service::guest_uid`), samma på alla sajter som tar den tjänstens konton. Det är under det
  numret allt sparas.
- **Sajten ger inga konton.** `register`, `login` och de andra svarar 403 och säger var kontona finns.
  `/.well-known/vy-id` svarar 404. Användarnas egna sidor, bygget och Brev kräver egna konton och går
  inte att slå på.
- **Webbläsare loggar in hos tjänsten** och kommer tillbaka med ett pass ("En inloggning, alla sajter").
  Har sajten sidan `koppla` kan en kod också godkännas där från VyberWeb. Webbutfärdarens nyckel gör servern själv i `webb-issuer.key` bredvid det andra,
  om `VY_WEBB_ISSUER_KEY` inte är satt.
- **Antingen eller.** Finns det egna konton i katalogen tar sajten inte en annans: den visas som
  vanligt, är ingen ID-tjänst och säger varför i loggen.
- **Byter sajten tjänst, eller tjänsten nyckel**, slutar alla kopplade webbläsare att gälla. Den som
  har tjänstens gamla nyckel är alltså ingen här när den nya är inskriven.

Två saker är sämre än med egna konton, och de hör ihop: sajten får inte veta om kontot tas bort eller
får ett nytt lösenord hos tjänsten. Ett intyg gäller som längst i certifikatets sju dagar, och en
webbläsare som kopplas den sista av dem i trettio dagar till: trettiosju som mest. Den som vill
avsluta en koppling tidigare trycker "Logga ut" på sajten, eller gör det på dess `koppla`. Det som är sparat ligger kvar tills någon
sparar noll byte; servern städar inte bort det som ingen använder. Hoten står i
`docs/reviews/hotanalys-konton-fran-en-annan-tjanst.md`.

## Tjänsten över HTTP

En `vy-serve` som startas med en katalog för konton (`--id-dir`, `VY_ID_DIR`) är en ID-tjänst. Den
signerar som det värdnamn sajten startades med (`--host-name`), aldrig som ett namn en begäran bar
med sig. Dess publika nyckel står på `/.well-known/vy-id`.

Varje anrop är en `POST` till `/_vy/id/<verb>` med en binär kropp på högst 1 024 byte, som börjar
med versionen 1 (de med passnycklar högst 4 096). Ett svar med annan status än 200 är några ord på engelska.

| Verb | Kropp efter versionen | Svar efter versionen |
| --- | --- | --- |
| `nonce` | – | en fråga att signera över (88 byte som gäller i två minuter, en gång) och vad ett lösenord kostar att räkna om här (tre tal) |
| `params` | namnet | hur lösenordet räknas om: tre tal och ett salt |
| `register` | namn, omräkning (tjänstens egen, annars nekas den), salt, inloggningsnyckel, identitet, låst identitet, nonce, signatur | certifikatet, med numret tjänsten gav kontot |
| `login` | namn, nonce, signatur med inloggningsnyckeln | den låsta identiteten och certifikatet |
| `renew` | kontonummer, nonce, signatur | ett nytt certifikat |
| `password` | kontonummer, omräkning (tjänstens egen), nytt salt, inloggningsnyckel, låst identitet, nonce, signatur | – |
| `delete` | kontonummer, nonce, signatur | – |
| `check` | nonce, intyg | nivå, kontonummer och namn |
| `webb-begin` | webbnyckel, nonce, signatur med webbnyckeln | en kod på åtta tecken (`ABCDEFGHJKLMNPQRSTUVWXYZ23456789`) som gäller fem minuter, en gång |
| `webb-wait` | webbnyckel, koden | `0` medan koden väntar, `1` när den är godkänd; utan nonce och signatur, under en egen gräns på 600 i minuten per adress |
| `webb-cert` | webbnyckel, nonce, signatur med webbnyckeln | `0` medan koden väntar, eller `1` och ett webbcertifikat för ett dygn |
| `webb-end` | webbnyckel, nonce, signatur med webbnyckeln | – |
| `webb-code` | koden, nonce, intyg med identitetens eget certifikat | hur många sekunder sedan koden gjordes (fyra byte), och `1` om den begärdes från samma adress som frågar, annars `0` |
| `webb-approve` | koden, nonce, intyg med identitetens eget certifikat | – |
| `webb-list` | nonce, intyg med identitetens eget certifikat | antal, och för varje webbläsare dess id (8 byte), när den kopplades och när kopplingen tar slut; sist hur många passnycklar kontot har |
| `webb-remove` | webbläsarens id, nonce, intyg med identitetens eget certifikat | – |
| `webb-passkeys` | nonce, intyg med identitetens eget certifikat | – ; alla passnycklar är borttagna och alla webbläsare utloggade |
| `pk-name` | namnet, webbnyckel, nonce, signatur med webbnyckeln | numret kontot får; namnet hålls i fem minuter |
| `pk-register` | namnet, webbnyckel, nonce, signatur, passnyckelns id och publika halva | – ; webbläsaren är kopplad |
| `pk-login` | vilket konto (16 byte), webbnyckel, passnyckelns id, authenticatorData, clientDataJSON, dess signatur, nonce, signatur med webbnyckeln | – ; webbläsaren är kopplad |
| `pk-adding` | vilket konto, webbnyckel, nonce, signatur | – ; `pk-add` därifrån går bra i fem minuter |
| `pk-add` | passnyckelns id och publika halva, vilket konto, webbnyckel, nonce, signatur | – |
| `pk-list` | vilket konto, webbnyckel, nonce, signatur | nivå, om inloggningen är färsk, passnycklarna och de kopplade webbläsarna |
| `pk-remove` | vad (0 passnyckel, 1 webbläsare, 2 alla andra webbläsare), id, vilket konto, webbnyckel, nonce, signatur | – |
| `pk-delete` | vilket konto, webbnyckel, nonce, signatur | kontots nummer |
| `pk-code` | vilket konto, webbnyckel, nonce, signatur | en kod på åtta tecken för programmet, i tio minuter |
| `claim` | som `register`, med koden före noncen, signerad med den nya identiteten | certifikatet |
| `pass` | sajtens värd, koden där, nonce, intyg med webbcertifikatet | passet |
| `pass-in` | webbnyckel, passet; på sajten som tar tjänstens konton | – ; webbläsaren är kopplad där |

"Vilket konto" är numret på det sidan visar, eller nollor för det som är inloggat. Är det ett annat svarar
tjänsten `409` på en passnyckel och `412` på resten, och gör ingenting.

De som börjar med `webb-` hör till webbvisningen (`docs/webb/W4.md`, steg C, SPEC-7.2.7): en webbläsare kopplas
till kontot från VyberWeb, på sajtens sida `koppla`, utan lösenord och utan identitetens nyckel.
På en sajt med kopplingen för assistenter (`docs/bygg/README.md`, steg 3) svarar `vy-serve` själv
`webb-code` och `webb-approve` för en kod som en assistents inloggningssida visar: `webb-code` med
`1` och värden som assistentens token går till och värden kontot publicerar på efter det vanliga
svaret, och `webb-approve` med `1`. En annan kod går till tjänsten som förut.
Webbcertifikaten är `VYC1` som identitetens, men från en egen utfärdare med en egen nyckel och
värden `webb.<värd>`, och ingen annan server känner den: de gäller bara hos tjänsten själv, i
`check` och därmed för `/_vy/keep/`, och aldrig för att koppla, lista eller ta bort en webbläsare.
Ett konto har högst fem kopplade webbläsare (en sjätte tar den äldstas plats), och en koppling gäller 30
dagar från godkännandet.
En adress (en IPv4-adress, eller ett IPv6-nät på 64 bitar) har högst åtta koder som väntar. Ett
nytt lösenord tar bort kontots alla kopplingar, och så gör det att kontot tas bort; en session
under `/_vy/keep/` som en webbläsare öppnade slutar gälla när dess koppling tas bort. Kopplingarna
sparas i `webb-pairings` bredvid kontona; går filen inte att skriva svarar tjänsten 500, och
ingenting är ändrat.

Signaturerna är Ed25519. Varje signerad sak börjar med en egen etikett (`vy_id::tag`), så att en
signatur gjord för ett ändamål aldrig gäller för ett annat. Varje begäran till tjänsten har
dessutom tjänstens värdnamn under signaturen, och ett certifikat har det i sig, så att det som
gjorts för en tjänst inte gäller hos en annan.

Bakom en proxy räknas den som frågar efter adressen i `X-Real-IP`. En begäran med två sådana huvuden
har ett som någon annan än proxyn skrev: då tros ingen av dem, och den som frågar delar gräns med
dem som saknar adress.
Exakt vilka byte som står var finns i `crates/vy-id/src/service.rs` och `client.rs`.

## Prova utan fönster

```sh
vy-serve --dir site --id-dir id-data &                 # en tjänst på localhost:8080
vy-cli id register localhost:8080 ada --file ada.id    # lösenordet läses från tangentbordet
vy-cli id who --file ada.id
vy-cli id check --file ada.id                          # tjänsten säger vem filen är
vy-cli id login localhost:8080 ada --file annan-dator.id
```

Filen som `--file` pekar ut **är** identiteten: den som läser den är kontot.

## På Railway

Bilden pekar ut `/data/id` för kontona. Utan en volym där skulle tjänsten börja om från noll vid
varje ny version: kontona försvann, tjänsten fick en ny nyckel och alla namn blev lediga för vem som
helst. Därför är sajten **ingen ID-tjänst på Railway förrän en volym är monterad** som rymmer
katalogen: servern läser `RAILWAY_VOLUME_MOUNT_PATH`, som Railway sätter när en volym finns, och
säger annars i loggen varför den inte är en ID-tjänst. Sidorna och rummen serveras som vanligt.

Lägg till en volym i Railway med monteringsvägen `/data`. Sedan säger loggen vid start hur många
konton tjänsten har och vilken nyckel den signerar med. Två saker att veta:

- **Värdnamnet är permanent i praktiken.** Det står i varje certifikat och under varje signatur.
  Byter sajten namn slutar alla sparade identiteter att gälla; kontona finns kvar och öppnas med
  namn och lösenord under det nya namnet. Bestäm namnet innan folk skaffar konton.
- **Ett kort avbrott vid varje ny version.** Med en volym kör Railway inte den gamla och den nya
  versionen samtidigt, så sajten är borta några sekunder när en ny version tas i drift.

Går katalogen inte att använda (nyckeln saknas medan kontona finns, en annan tjänst har den, den
går inte att skriva i) startar sajten ändå, utan ID-tjänst, och loggen säger varför.

### Webbutfärdarens nyckel (webbvisningen, steg C)

Tjänsten har en **egen nyckel för webbcertifikaten**. Servern gör den själv vid första starten och
sparar den i `webb-issuer.key` bredvid `issuer.key`; ingen behöver göra något. Den som hellre har den
som en hemlighet hos värden gör så här, och då gäller den i stället för filens:

1. Gör nyckeln på din egen dator, med en rad i en terminal. Med `openssl` (macOS, Linux, Git Bash):

   ```sh
   openssl rand -hex 32
   ```

   I Windows, i PowerShell (också Windows PowerShell 5.1, som följer med Windows), med .NET:s
   kryptografiska slumpkälla:

   ```powershell
   $b = New-Object byte[] 32; [System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b); -join ($b | ForEach-Object { $_.ToString('x2') })
   ```

   Båda skriver 64 hextecken. Kör kommandot en gång till om du vill byta nyckel senare.
2. I Railway: öppna tjänsten, **Variables**, och lägg till variabeln **`VY_WEBB_ISSUER_KEY`** med de
   64 hextecknen som värde. Railway startar om tjänsten.
3. Loggen säger vid start `id: browsers are paired from VyberWeb (vy://<värd>/koppla); their
   certificates are by webb.<värd>`. Nyckeln själv skrivs aldrig ut.

Variabeln läses av servern när den startar, inte av bygget: den gäller från nästa omstart. Med ett
värde som inte är 64 hextecken kopplar sajten inga webbläsare (`webb-begin`, `webb-cert` och de andra
svarar 503), loggen säger varför, och webbvisningen kör sidorna som gäst. En nyckel som är tjänstens egen godtas inte.
Byts nyckeln gäller webbläsarnas certifikat inte längre; kopplingarna finns kvar, och nästa gång
en sida öppnas i webbläsaren får den ett nytt certifikat med den nya nyckeln. Tas variabeln
bort gäller filens nyckel igen.

## En sida frågar: så ser det ut i koden

Sidans manifest begär `identity` och anger `"abi": "1.4"`. I sidan:

```rust
use vy_sdk::id;

// I hanteraren för ett klick: frågan kom från sidans server.
let request = id::sign(&question)?;

// Senare, i App::event:
Event::IdSigned { request, assertion: Ok(bytes) } => { /* skicka bytes till servern */ }
Event::IdSigned { request, assertion: Err(why) } => { /* Denied, Net eller Oom */ }
```

På servern prövas intyget med `vy_id::verify_assertion` (avsnittet ovan). Sidan själv kan läsa
vad intyget säger med `id::said`, för att visa ett namn medan servern svarar, men den kan inte
pröva det och ska inte låta det avgöra något.

Utan fönster går hela vägen att köra: ett konformansfall anger vem användaren är och vad den svarar
(`identity = {…}` i `conformance/cases.toml`, SPEC-G.2.8), och `modules/intyg` är en sida som
frågar och visar svaret. Hoten och vad som begränsar dem står i
`docs/reviews/hotanalys-identitet-2.md`.

## Det som inte är byggt än

- Att byta tjänstens nyckel.
- Återställning för den som varken har lösenordet eller en passnyckel. Den som bara har ett lösenord och
  tappar det kommer inte in. En stulen identitet spärras från `/konto`, och det kräver också en passnyckel;
  `vy-cli id password` byter bara lösenordet.
- Att en server litar på flera ID-tjänster går i funktionen ovan, men `vy-serve`s egen `check` litar
  på en: sig själv, eller den i `VY_ID_TRUST`.
- Arena sparar inställningar och tangenter under kontot, men ingen statistik än.
