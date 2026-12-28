# Granskning 0206 – Inloggning i webbläsaren, en länk för Claude, och hela Vy-ID

Granskat: PR #164, grenen `bygg-lank` vid `da1a5a7`, och rättningarna till och med `b57316e`. Den bygger på PR #163 (granskning 0205).
Jag skrev inte koden. Sist finns säkerhetstestet av hela Vy-ID, som ägaren har bett om.

**Vad ändrades.** Man gör ett konto i webbläsaren med en passnyckel och är samma person på andra sajter. På `/bygg` kopplar man Claude
eller gör en nyckel. Användares sidor visas för vem som helst på `/~namn/sida`.

**Spec-id som berörs.** Nya: SPEC-7.2.11, 7.2.12 och 7.2.13. Ändrad: SPEC-7.2.7. Inget fryst rörs.

**Risk.** Den som drabbas är en person med ett konto: någon annan publicerar i dess namn, eller kontot försvinner för gott.

**Svaret på huvudfrågan.** Jag hittade inget sätt att bli någon annan utifrån, och en användares sida når inte sajtens konton, rum eller
det andra har sparat. Två saker måste rättas först: kravet på passnyckeln går att gå förbi vid en öppen dator, och fel konto kan bli borttaget.

## Fynd

*Säkert* betyder att jag har kört det. *Läst* betyder att det bara är sett i koden.

**Allvarligt – rättas före sammanslagning**

1. **Vid en öppen dator går det att göra en publiceringsnyckel utan passnyckeln** (`sidor.rs:1105`). *Säkert.* `/bygg` kräver en
   inloggning under de senaste tio minuterna för att göra en nyckel. Men `/_vy/sidor/open` tar emot en webbläsares certifikat utan att
   fråga hur gammal inloggningen är. En webbläsare som loggades in tre timmar tidigare fick nej (401) på `/bygg`, men sedan ja på
   `open` och `create`, och fick en `vypk_`-nyckel. Det kräver några rader i webbläsarens konsol, inget mer. Nyckeln:
   - bygger och publicerar i personens namn när sajten signerar sidorna, som den gör för allt från `/bygg` (läst), och har inget slutdatum,
   - syns inte på `/bygg`,
   - gäller efter ett nytt lösenord.

   Samma biljett kunde också köra "Börja om", som tar bort alla sidor, efter lösenordsbytet. Luckan finns redan på main, men där är
   användares sidor avstängda. Den här PR:en slår på dem (`Dockerfile:113`).
   *Förslag:* neka webbcertifikat i `open`, som kopplingen för assistenter redan gör (`by_the_service` i `mcp.rs`). Webbvisningen når inte
   `open`, så inget slutar fungera. Låt ett nytt lösenord ta bort biljetter och publiceringsnycklar, och visa nycklarna på `/bygg`.
2. **Fel konto tas bort, eller får assistenten** (`konto.mjs:129, 409, 468, 510`; `bygg.mjs:57`). *Säkert, i Chrome.* När inloggningen är
   äldre än tio minuter ber sidan om passnyckeln igen, men godtar vilket kontos passnyckel som helst och fortsätter sedan med det kontot.
   Jag stod på Adas kontosida, tryckte "Ta bort kontot för alltid" och svarade med Bos passnyckel: Bos konto togs bort och Adas
   fanns kvar. På samma sätt sa frågan "lägga ut dem som ada_l", men Claude kopplades till Bo. Det drabbar den som har två konton, och en
   familj som delar dator.
   *Förslag:* be bara om kontots egna passnycklar, och pröva efteråt att numret är detsamma innan något görs. Låt även servern få veta
   vilket konto som menas.

**Måttligt**

3. **En passnyckel som någon annan har lagt till syns inte i VyberWeb** (`modules/koppla/src/lib.rs:370, 469`). *Säkert.* Den som får sin kod
   godkänd på `koppla` kan inom tio minuter lägga till en egen passnyckel. Tar man bort webbläsaren loggar den bara in igen. `koppla`
   säger motsatsen: att webbläsaren gäller "bara på sajtens egna sidor" i 30 dagar, och att en borttagen "får logga in igen med en ny kod".
   Ett nytt lösenord hjälper, men det säger ingen. *Förslag:* rätta texterna, och låt `koppla` visa passnycklarna.
4. **Ett ja räknas utan att frågan har synts** (`konto.mjs:288`). *Säkert.* SPEC-7.2.12 säger att frågan ska ha synts i 0,7 s. Klockan går
   också i en dold flik: ett klick 22 ms efter att fliken blev synlig räknades, och sajten fick namn och kontonummer. En sida kan lägga
   ett eget fönster ovanpå, be om ett dubbelklick och stänga det efter det första. Det gäller "Tillåt" också.
   *Förslag:* räkna från när fliken syns och har fokus, och börja om när den tappar det.
5. **En enda besökare kan stänga anmälningarna för alla** (`sidor.rs:568`). *Säkert.* Gränsen är 60 i timmen för hela sajten. Efter 60 från en
   adress fick en annan besökare nej om en annan sida. Efter 1 MiB sparas inget mer; då står det bara i loggen. Anmälan är det enda
   sättet för en besökare att larma om elakt innehåll. *Förslag:* en egen gräns per adress och per sida, långt under den gemensamma.
6. **Fel på disken eller en omstart i fel ögonblick lämnar rättigheter kvar** (`assistants.rs:548, 566`; `sidor.rs:711`). *Säkert.*
   - Kunde filen med assistenter inte skrivas sa ett nytt lösenord ändå "klart", och nyckeln fungerade fortfarande.
   - Dog servern mellan att kontot togs bort och att sidorna gjorde det, låg sidan ute igen efter omstarten och nyckeln öppnade kopplingen.
     Den gäller i ett år.

   *Förslag:* säg ifrån när det inte gick, som för webbläsarna, och låt starten ta bort det som hör till konton som inte finns.
7. **Den elfte från samma adress får veta det för sent** (`passkey.rs:416`). *Säkert.* Tio konton om dygnet per adress prövas först när
   passnyckeln redan är gjord. Personen får "Det blev för många försök" och en passnyckel i telefonen som inte hör till något. En skola eller
   ett mobilnät delar ofta en adress. *Förslag:* pröva gränsen redan i `pk-name`, och fundera på en högre.
8. **`konto.mjs` är inte stabilt** (rad 263). Det föll fyra av fyra gånger här, på "the account". Provet läser sidan innan listan har hunnit
   ritas; det är provets fel, inte sidans. Med den raden rättad föll i stället steget på rad 321, två av två. Provet är en grind i CI.

**Ringa**

9. **En passnyckel kan logga in någon annans webbläsare** (`passkey.rs:498`). *Säkert.* `pk-login` kräver ingen signatur av webbläsarens egen
   nyckel, som alla andra anrop gör. Den som vet Adas publika webbnyckel kan byta hennes inloggning till sin egen, så att hon sparar sitt hos
   den. Nyckeln är svår att få tag på. *Förslag:* kräv signaturen.
10. **Passet kan bli kvar i adressen** (`konto.mjs:36, 48`). *Säkert.* Leder vägen tillbaka till en sida utan webbvisning, som `/`, tar ingen bort
    det. Med en länk och en egen kod loggade jag in som offret på den andra sajten, men bara genom att läsa offrets adressrad inom
    två minuter. *Förslag:* skicka bara tillbaka till `/webb/`.
11. **"Nej" skickar vidare till den sajt länken nämner** (`konto.mjs:447`). *Läst.* Vem som helst kan göra en länk till sajten där Nej leder till
    dem. Kopplingen för assistenter undviker det redan. *Förslag:* stanna, och visa en länk.
12. **"Koppla Claude?" visas för varje sida på claude.ai och dess underdomäner** (`konto.mjs:224`). *Säkert.* Till exempel godtas
    `claude.ai/logout?returnTo=…`, registrerad av vem som helst. Det blir farligt först om en sådan sida skickar vidare.
    *Förslag:* använd namnet bara för Claudes riktiga svarsadress.
13. **Loggen får hela adressen** (`lib.rs:2007`). *Säkert.* Där står vilken sajt någon loggar in på, koden och assistentens begäran. Koden är
    värdelös ensam. *Förslag:* logga bara sökvägen, som kopplingen redan gör.
14. **Användares filer ligger på sajtens origin utan skyddshuvuden** (`sidor.rs:794`). *Säkert.* Bara fem ofarliga filtyper godtas, så jag hittade
    inget att utnyttja. *Förslag:* `nosniff` och en tom policy.
15. **VyberWeb öppnar `vy://www.vyber.se/~ada/spel`** under sajtens namn. *Säkert.* Det sker i begränsat läge, utan nät och lagring, men sidan ser
    ut att vara sajtens. Hotanalysen nämner det inte.
16. **Namnen `vyber`, `vyberweb` och `vy_id` är lediga** (`service.rs:61`). *Säkert.* *Förslag:* reservera dem innan inloggningen öppnar.
17. **Smått på `/konto`.** *Läst.* Har sidan stått öppen i tio minuter säger knapparna "Logga in en gång till först" utan att erbjuda det.
    Passnycklarna har bara ett datum, så det är svårt att se vilken som är fel. Att ta bort en sida på `/bygg` kräver ingen passnyckel.

**Rättat under granskningen.** Tre tester var röda vid `da1a5a7`: `mcp.rs` (sidans adress hade blivit en lista) och två i `release.rs`. De är
gröna hos mig vid `b57316e`.

## Vy-ID, hela

Prövat som angripare, i Rust mot tjänsten och servern och i Chrome med virtuella passnycklar: mina egna prov och författarens, som jag
har läst och kört.

| Angrepp | Resultat |
| --- | --- |
| Bli någon annan med ett gammalt, ändrat eller lånat svar | Höll: en begäran gäller en gång, för sin värd och sitt ändamål |
| Passnyckel från fel adress, inbäddad, utan igenkänning eller kopierad | Höll |
| Ett pass på fel sajt, två gånger, för sent eller i en annan webbläsare | Höll; se fynd 10 |
| Begära något från en annan sajts sida, eller visa inloggningen i en ram | Höll; se fynd 4 för dubbelklicket |
| Skicka svaret vidare: `//`, `\`, `@`, kodade tecken, `javascript:` | Höll, utom Nej-knappen (fynd 11) |
| HTML eller skript i namn, titel och text | *Läst:* allt skrivs som text, och policyn tillåter bara sajtens skript |
| 21 sökvägar i och kring `/~`, som `..`, `%2e`, `%2f`, `.tmp`, `_vy/id` och `_vy/keep` | Höll: inget av sajtens gick att nå |
| En användares sida som begär nät och identitet, med mig inloggad | Höll: den fick inget, och ingen fråga ställdes |
| `vybk_` som publiceringsnyckel eller för att förnya sig | Höll: den öppnar bara kopplingen |
| Kravet på tio minuter | Höll på `/bygg` och `/konto`, men inte via `sidor/open` (fynd 1) |
| Nytt lösenord | Webbläsare, passnycklar, assistenter, `vybk_` och väntande koder dog. `vypk_` och biljetter gjorde det inte (fynd 1) |
| Borttaget konto | Allt borta, också efter omstart och för en kod på väg, utom i fynd 6 |
| Blockerat konto | Nyckel, ny nyckel och sidor nekas. Men det kan fortfarande logga in på alla sajter: ägaren kan inte stänga ett konto |
| Omstart och en klocka som går bakåt | Höll: gamla frågor nekas |
| Klientens plånbok | *Läst:* nyckeln lämnar aldrig sin tråd, och en sida får bara intyg för sin egen origin |

**Känt sedan tidigare och fortfarande sant** (granskning 0065 och `hotanalys-identitet.md`): den som har ett helt IPv6-nät (/48) kan stänga tjänsten
för andra. 65 536 anrop på en minut räckte för att neka alla nya adresser. Många adresser kan också ta alla 100 000 kontoplatser.

**Nytt om kostnaden.** Varje inloggning skriver om hela filen med kopplingar, och ibland den med passnycklar, medan alla andra väntar. Med
50 000 stora passnycklar (57 MB) tog en inloggning 1,6 s i ett släppbygge. Det märks först med många konton.

**Att tänka på.** Ett intyg säger inte vad det ska användas till: samma intyg duger för `check`, ett pass, en ny webbläsare och
publiceringen. I dag får bara sajtens egna sidor sådana, så det går inte att utnyttja. Och den som bara har passnycklar har ingen
knapp som kastar ut allt på en gång: webbläsare, passnycklar, assistenter och nycklar.

**Bevis.** Gröna hos mig: alla tester i `vy-id`, `vy-dev` och `vy-manifest`, och alla i `vy-serve` utom ett som behöver Arenas byggda regelmodul.
`spec_trace.py` ger 467 av 467. Mina egna prov är inte kvar i repot. Inga guldbilder ändrades.

**Nya beroenden.** Inga. `ring`, som redan fanns, prövar passnycklarna.

**Hotbild.** Två nya hotanalyser. De saknar fynd 2, 3 och 15, och två rader stämmer inte: den om lånad dator (fynd 1) och den om 0,7 s (fynd 4).

**Inte prövat.** En riktig telefon, Safari, Firefox, riktiga passnycklar, claude.ai:s sida av kopplingen, Railway och byggtjänsten. Att en annan
persons länk till claude.ai inte fungerar beror på att claude.ai prövar `state`; det har jag inte sett. CI har inte kört `b57316e`.

**Rekommendation.** Merge efter fynd 1 och 2, och 8 så att CI går att lita på. Ta 3–7 i samma vända eller före den första inbjudan till andra
användare. 9–17 kan vänta. Fynd 1 och 2 behöver en omgranskning.
