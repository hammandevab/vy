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
