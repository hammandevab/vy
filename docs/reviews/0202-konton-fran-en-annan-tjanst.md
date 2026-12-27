# Granskning 0202 – Sidor sparar mer per konto, och en sajt kan ta en annan ID-tjänsts konton

PR #160, granskad tre gånger: `41cd162` mot `0d424cc`, sedan rättelserna till `00a1f13` och till `398d9c0`. Jag skrev inte
koden. Mina prov är borttagna.

**Läget nu.** Inget som måste rättas före merge är kvar. Av fjorton fynd är elva rättade. De tre andra är ringa och får vänta.

**Vad ändrades.** En sida får spara 32 KiB per konto på sajten i stället för 1 KB. Det skickas i delar, och hela sajten sparar
högst 256 MiB. En sajt utan egna konton kan ta emot Vy-ID från en annan tjänst: den som driver sajten skriver in tjänstens värd
och nyckel i `VY_ID_TRUST`.

**Spec-id som berörs.** SPEC-7.2.7, i två egna commit. Den stämmer med koden. Inget fryst är rört.

**Risk.** Någon blir någon annan på en sajt, eller sparade framsteg i ett spel försvinner. Jag hittade inget sätt att bli någon
annan, inte heller när `VY_ID_TRUST` byts.

**Bevis.** `vy-id` webb_tests: 17 av 17. `vy-serve` keep: 20 av 20. `spec_trace.py`: 462 av 462. Sju guldbilder för `koppla` är
ändrade, bara för den nya meningen i fynd 4; jag har sett en av dem.

**Nya beroenden.** Inga.

**Hotbild.** Ingen ny ABI-import. Hotanalysen stämmer med koden.

**Inte prövat.** Railway, en riktig webbläsare och VyberWeb. Proven i `vy-dev` och `modules/koppla`, clippy och resten av sviten
kör CI. Nyckeln för `www.vyber.se` i dokumenten har den som skrev koden jämfört med tjänstens egen; det har inte jag.

**Rekommendation.** Merge när CI är grön.

## Fynden

| Fynd | Allvar | Läge |
| --- | --- | --- |
| 1. Kopplade webbläsare följde med när sajten bytte tjänst eller nyckel | medel | Rättat |
| 2. Två som sparade samtidigt fick båda "sparat", men bara det ena fanns | medel | Rättat |
| 3. Ett konto kunde få sajten att tro att den var full | medel | Rättat |
| 4. Sidan `koppla` sade att ett nytt lösenord räcker | medel | Rättat |
| 5. Några få konton kunde hindra alla andra från att spara i delar | medel | Rättat |
| 6. Det som sparats städas aldrig | ringa | Öppet: loggen säger när det är fullt, inget städas |
| 7. Små fel i `VY_ID_TRUST` var svåra att förstå | ringa | Rättat |
| 8. Halva filer blev kvar | ringa | Rättat |
| 9. Texter som inte stämde | ringa | Rättat |
| 10. Handboken var inte omgjord | medel | Rättat |
| 11. Två klienter för samma konto stoppade varandra | medel | Rättat |
| 12. En sida som öppnas medan kontot tas bort kan spara efteråt | ringa | Öppet: fanns före PR:en |
| 13. En tom nyckelfil som inte gick att ta bort kraschade servern | ringa | Rättat |
| 14. En mycket långsam lina kan inte spara de största filerna | ringa | Öppet: nytt i sista rättelsen |

**Rättade, och hur jag vet det**

- **1.** Kopplingen minns tjänstens värd och nyckel. Jag bytte till en annan tjänst och tillbaka, och till en ny nyckel för samma
  tjänst: webbläsaren nekades varje gång.
- **2.** Ett lås hålls från prövningen tills filen är på plats. Mot en riktig server fick 0 av 300 par dubbelt "sparat", mot 229
  före rättelsen. Den ena fick 200 och den andra 412, varje gång.
- **3.** Räkningen stämde med disken i 300 varv med samtidiga sparningar, och efter att sex trådar arbetat om vartannat i 20
  sekunder. De låste sig aldrig.
- **4.** Texten säger nu att en webbläsare du tar bort där slutar gälla genast, och det gör den.
- **5.** Ett konto som försökte börja 252 försändelser fick börja en. Att fylla minnet kräver omkring 1 000 konton (räknat).
- **7 och 8.** Citattecken och stora bokstäver tas emot, `https://` ger ett begripligt fel, och `.tmp`-filer tas bort vid start.
- **9 och 10.** De två sista raderna är ändrade. Jag räknade fram handboken ur sina delar som `vy-dev` gör, och den är lika byte
  för byte.
- **11.** Den som är på väg får bli klar och den andra väntar. Jag lät två och tre klienter för ett konto skicka 3, 10 och 34
  delar samtidigt, på samma sida och på olika, med 20–400 ms mellan delarna. Alla blev klara i alla 48 fall, den sista efter 39
  sekunder. Före rättelsen blev ingen klar på tio minuter med 10 eller 34 delar. Slutar en klient halvvägs får nästa börja
  efter fem sekunder.
- **13.** Servern säger nu vad som är fel och kopplar inga webbläsare. En tom fil som går att ta bort görs om.

**Öppna**

- **6.** Den som har tagit bort sitt konto hos den andra tjänsten kan inte själv tömma det som ligger kvar på sajten. Skriv det i
  `docs/identitet/README.md`, och städa filer som ingen har öppnat på länge när det behövs.
- **12.** I 8 av 200 försök sparade en sådan session en fil åt ett konto som inte finns. Det löser sig om `open_session` frågar
  `check` efter att den tagit fillåset.
- **14.** En försändelse glöms efter 30 sekunder även när den är på väg. Fulla 32 KiB är 34 delar, så varje del får ta högst 0,9
  sekunder. Med 0,95 gick det efter tre omstarter, med 1,5 aldrig på tio minuter. Rättelse: låt bara tystnaden på fem sekunder
  gälla så länge ingen annan för kontot väntar. Mindre sparningar märker inget.

**Mina prov, för den som vill skriva om dem.** *Fynd 1:* öppna samma katalog flera gånger med olika `trust` och fråga `check` med
webbcertifikatet. *Fynd 2:* två sessioner för ett konto, en `part` 0 av 1 från var sin tråd bakom en barriär. *Fynd 3:* två `save`
samtidigt, sedan en tom, och jämför `all_kept` med disken. *Fynd 5:* fyra sessioner på var och en av 63 sidor. *Fynd 11 och 14:*
klienter i låtsad tid (`reply_at`) som gör vad tabellen i README säger vid 409, 412 och 429. *Fynd 12:* `open` och `delete` från
var sin tråd, sedan `save`. *Fynd 13:* en tom nyckelfil med `chattr +i`. Proven för fynd 1, 2, 3 (de 300 varven) och 12 kördes på
`00a1f13`, resten på `398d9c0`. Alla utom socketprovet i fynd 2 anropar koden direkt, i ett bygge utan optimering.
