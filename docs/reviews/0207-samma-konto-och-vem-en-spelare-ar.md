# Granskning 0207 – Samma konto i programmet, och vem en spelare är

Granskat: grenen `kontot-i-programmet` vid `e0e9c44`, det som skiljer den från `bygg-lank` (granskning 0206). Jag skrev inte koden.

**Vad ändrades.** Ett konto från webbläsaren tas in i VyberWeb med en kod från `/konto`, och samma kod byter ett glömt eller stulet lösenord.
Ett rum för flera spelare kan få veta vem en spelare är. Mallens Dockerfile försöker igen när GitHub inte svarar.

**Spec-id som berörs.** Ny: SPEC-7.2.14. Rummens `who` står i `docs/multiplayer/README.md`. Inget fryst rörs.

**Risk.** Den som drabbas är en person med ett konto i VyberWeb: någon annan kan ta hela kontot och låsa ute ägaren för gott.

**Svaret på huvudfrågan.** Rummens del håller. Koden gör det inte: den är gjord för att rädda ett stulet konto, men den är också det
snabbaste sättet att stjäla ett.

## Fynd

*Säkert* betyder att jag har kört det. *Läst* betyder att det bara är sett i koden.

**Allvarligt – rättas före sammanslagning**

1. **Den som får en webbläsare godkänd på `koppla` kan ta hela kontot** (`passkey.rs:712, 753`). *Säkert.* Ada har ett konto i VyberWeb och luras att
   godkänna någon annans kod. Den webbläsaren räknas som nyss inloggad i tio minuter. Den bad om en kod, och koden gav angriparen ett eget
   lösenord och en ny identitet. Därefter fick Ada nej på allt: sitt lösenord, att förnya, och att byta lösenord. Har hon ingen passnyckel finns
   ingen väg tillbaka. Före den här grenen kunde hon slänga ut angriparen med ett nytt lösenord, så länge kontot fanns kvar. `koppla` säger bara att
   webbläsaren "kan lägga till en passnyckel". Samma sak gäller den som lånar en dator där någon nyss har loggat in.
   *Förslag:* att byta ett lösenord som finns ska kräva en inloggning med en passnyckel som har funnits på kontot en tid, till exempel ett dygn.
   En webbläsare som kopplades med en kod räcker aldrig, inte heller med en passnyckel den själv nyss har lagt till. Det berör inte det
   vanliga fallet, ett konto utan lösenord.
2. **Koden gäller fast personen har bytt lösenord eller loggat ut webbläsaren** (`passkey.rs:753`; `service.rs:1059`). *Säkert, båda.* Ada märker
   något, byter lösenord som hon ska, och den främmande webbläsaren åker ut. Men koden den redan hade hämtat gav ändå angriparen kontot en
   sekund senare. Koden lever i tio minuter, och inget avslutar den.
   *Förslag:* ta bort koden vid nytt lösenord och när webbläsaren loggas ut, och pröva vid bytet att webbläsaren fortfarande är inloggad.

**Måttligt**

3. **Vem som helst kan avsluta någons kod** (`passkey.rs:789`). *Säkert.* Fem fel avslutar den, och det räcker att veta namnet. Fem försök från en annan
   adress, och den rätta koden gällde inte. En enda adress hinner med omkring 60 koder i minuten. Den som har stulit ett lösenord kan
   alltså hindra ägaren från att byta det, så länge hen vill. SPEC-7.2.14 säger att det ska vara så.
   *Förslag:* räkna felen per adress, och gör koden några tecken längre i stället för att avsluta den.
4. **Den gamla identiteten är inte ute genast** (`lib.rs:1228`; `hotanalys-inloggning.md:48`). Hotanalysen säger att den är ingens "genast" på sajten som
   har kontona. *Säkert:* en session för det sidor sparar, öppnad före bytet, kunde fortfarande skriva över Adas saker. Den gäller
   i tolv timmar. *Läst:* Brevs relä prövar bara tjänstens underskrift på certifikatet, så en enhet med den gamla identiteten kan gälla
   där i upp till sju dagar. *Förslag:* avsluta sessionerna och Brevs enheter vid bytet, eller skriv att det dröjer.

**Ringa**

5. **Dör servern mitt i bytet är de gamla publiceringsnycklarna kvar** (`lib.rs:1228`). *Säkert.* De fungerade efter omstarten. Listan över vems
   lösenord som är bytt finns bara i minnet.
6. **En främmande passnyckel överlever bytet.** *Säkert.* Vid ett vanligt nytt lösenord försvinner alla. Sidan ber personen ta bort dem hen inte
   känner igen, men de har bara ett datum. Hotanalysen nämner det inte.
7. **En kommentar säger fel** (`passkey.rs:710`). Den säger att koden bara ges till konton utan lösenord. Så är det inte, och så borde det kanske vara.

## Det som stämmer

- **Koden i övrigt:** fel kod, någon annans namn, två gånger, efter tio minuter och för ett borttaget konto ger nej, med samma ord. Det krävs en
  inloggning under de senaste tio minuterna, och ingen kod ges för ett annat konto än det sidan visar. Lösenordet skrivs aldrig i en webbläsare.
- **Efter bytet** kan den gamla identiteten varken förnyas, publicera eller logga in. Andra webbläsare och assistenter är ute, och kontots
  nummer är detsamma.
- **Vem en spelare är.** Jag hittade inget sätt att vara någon annan. Intyget ska vara för den här sajten och över en fråga som gäller en gång. Platsen
  pekas ut av spelarens egen biljett, och namnet kommer från servern, aldrig från sidan. Ett intyg från en annan sajt, ett använt, ett
  avkortat, en okänd biljett och en andra gång för samma plats ger nej.
- **Andras spel väntar inte** medan underskrifterna räknas, och den som inte sitter i ett rum kostar nästan inget (läst).
- **Regelmodulen** får bara den nya funktionen om den ber om den, och har fortfarande inga importer.
- **Mallens Dockerfile** gör fyra försök och ger sedan upp med ett fel. Jag körde slingan med ett `git` som misslyckas: den gick vidare
  när det tredje lyckades, och stannade när inget gjorde det. Mallen är den som `vy-dev new` skriver.

**Bevis.** Gröna hos mig: grenens egna tester för koden, rummen och mallen, och `spec_trace.py` med 468 av 468. Mina egna prov är inte kvar i repot.
Fynd 4 och 5 är körda strax före sammanslagningens sista ändringar, som inte rör den koden. Inga guldbilder ändrades utöver dem från `bygg-lank`.

**Nya beroenden.** Inga.

**Hotbild.** `hotanalys-inloggning.md` och `hotanalys-rum.md` är uppdaterade. Den första säger att den som har en nyss inloggad webbläsare "redan kan lägga till
en passnyckel eller ta bort kontot", som om koden inte gav mer. Den ger mer: ägaren kan inte längre ta tillbaka kontot (fynd 1). Fynd 2–6 saknas.

**Inte prövat.** VyberWebs eget fönster med ett namn och en kod, ett riktigt spel med `room_who`, Docker mot GitHub, och Brevs relä med en gammal
identitet. Hela sviten och CI är inte körda på grenen.

**Rekommendation.** Merge efter fynd 1, 2 och 3, med en omgranskning av dem. Rummens del och Dockerfilen kan slås ihop redan nu om de läggs för sig.

## Efter granskningen

Granskat: `e5dc7f4`, `69d56f9` och sammanslagningen `10ce99c`. Jag skrev dem inte, och försökte ta kontot igen.

| Fynd | Läge |
| --- | --- |
| 1 Hela kontot med en godkänd kod | Rättat: nej för webbläsaren som kopplades med koden, och nej med en egen ny passnyckel. Efter ett dygn går det, se nedan |
| 2 Koden överlever | Rättat: den dör med ett nytt lösenord och när webbläsaren loggas ut |
| 3 Vem som helst avslutar koden | Rättat: tio fel stänger bara den egna adressen i en timme, och ägarens kod gällde fortfarande |
| 4 Den gamla identiteten | Rättat: sessionen för det sparade nekas efter bytet. Brevs sju dagar står nu i hotanalysen |
| 5, 6 | Står i hotanalysen |
| 7 Kommentaren | Rättad |

**Kvar och nytt**

8. **Måttligt: ett konto utan lösenord kan tas för gott, och hotanalysen säger motsatsen.** *Säkert.* Där står att den som tar in ett sådant konto "kan kastas
   ut av den som har passnyckeln". Det gäller bara tills angriparen byter lösenord en gång till i programmet, för det tar bort alla passnycklar. Adas
   passnyckel öppnade sedan inget. Det kräver en dator där hon loggade in för högst tio minuter sedan, och den som sitter där kan redan
   göra samma sak på annat sätt (granskning 0206, fynd 24). Därför är det inget hinder, men meningen ska rättas.
   *Förslag:* be om passnyckeln varje gång en kod hämtas, i stället för att lita på tio minuter.
9. **Ringa: en borttagen passnyckel loggar inte ut den som använde den.** *Säkert.* Sidan säger "Ta först bort de passnycklar du inte känner igen". Den som
   nyss loggat in med en sådan, som har funnits i ett dygn, kunde ändå hämta en kod och ta kontot efteråt.
   *Förslag:* logga ut de webbläsare som kom in med den.

**Det som är kvar av fynd 1.** Den som har lurat till sig ett godkännande, lagt till en egen passnyckel och väntat ett dygn tar kontot om ingen har tittat
under tiden. *Säkert.* Ingen säger till ägaren. *Förslag före den första inbjudan:* låt VyberWeb berätta när en passnyckel har lagts till.

**Bevis.** Gröna hos mig på `10ce99c`: `passkey_tests` (18) och `connect_tests` (11), och mina egna prov. CI har inte kört grenen.

**Slutlig rekommendation: Merge**, efter PR 163 och 164, när meningen i fynd 8 är rättad och CI är grönt.

### Passnyckeln vid en öppen dator: `8fde71f` och `c332140`

Mot angriparen håller de: tio minuter har blivit en, en ny passnyckel får inte ta bort en äldre, och fynd 8:s mening är rättad. Men de drabbar ägaren.

10. **Hinder: ägaren till ett konto från VyberWeb kan inte längre ta bort en främmande passnyckel, och främlingen hinner före** (`passkey.rs`, `stands`).
    *Säkert.* Ada godkände en främmande kod, och främlingen lade till en egen passnyckel. En timme senare loggade Ada in med en ny kod för att ta bort
    den. Svaret var att logga in med en passnyckel, och den enda som fanns var främlingens. Med en ny egen fick hon vänta ett dygn. Främlingens är
    äldre och blir gammal nog först: den tog då bort Adas och fick koden till hela kontot. Före ändringen gick det att ta bort den direkt. `koppla` och
    hotanalysen säger fortfarande att det görs på `/konto`. Kvar finns bara `vy-cli id password`.
    *Förslag:* låt VyberWeb ta bort passnycklar på `koppla`, med identitetens eget intyg som `webb-remove`. Det har inte främlingen.
11. **Bör rättas samtidigt: en passnyckel till kan bli omöjlig att lägga till** (`konto.mjs:161`, `FRESH_PASSKEY_S`). *Säkert i tjänsten, läst i sidan.* Sidan
    gör passnyckeln först och får veta efteråt att inloggningen är för gammal. Har det gått en minut får personen alltså logga in och göra den en gång till.
    Tar det mer än en minut, som med en annan telefon och en QR-kod, blir det nej igen, fast sidan själv ger två minuter.
    *Förslag:* fråga om inloggningen före, och räkna minuten till när passnyckeln börjar göras.
12. **Ringa: "utloggad" gäller bara tills servern startar om.** *Läst.* Vilken passnyckel en webbläsare kom in med finns bara i minnet.

**Slutlig rekommendation, ändrad: Merge efter fynd 10, helst också 11.** Jag läste `c332140` och körde ett eget prov. Det som låg ocommittat i `vy-c` är
inte granskat, men löser inte fynd 10.

### Sista rättningarna: `ea47f60`, `38a8dd3` och `e8e29ab`

Lästa, inte körda. **Fynd 10 är rättat:** ägaren tar bort alla passnycklar och webbläsare på `koppla` med identitetens eget intyg. En webbläsares certifikat
duger inte, och en hämtad kod dör med webbläsaren. Kontot har alltid lösenordet kvar, så ägaren låser inte ut sig. **Fynd 11 är rättat:** sidan frågar innan
passnyckeln görs, och ger sedan fem minuter, en gång, för den webbläsaren. Att kontots första passnyckel räknas som gammal öppnar inget för den som kommer senare.

13. **Ringa: assistenter och nycklar är kvar efter "ta bort alla passnycklar".** En främling som hann göra en `vybk_`-nyckel kan publicera tills den tas bort på
    `/bygg`. *Förslag:* säg det i texten på `koppla` efteråt.

**Slutlig rekommendation: Merge**, efter PR 163 och 164 och när CI är grönt. De två handböckerna låg omgjorda men ocommittade i `vy-c` och ska med först;
annars stämmer de inte med `docs/identitet/README.md`.
