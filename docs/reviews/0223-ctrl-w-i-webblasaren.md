# #181 – Ctrl+W stänger inte ett spel i webbläsaren

Granskad commit: **c15d2454** (och d44f2942, `spec:`), mot `main`. PR-numret fanns inte när sidan skrevs.

**Dom.** Inte godkänd än: slå ihop efter fynd 1 till 4. Grundtanken håller i en riktig Chrome: Ctrl+W når spelet och ingen flik
stängs. Men skyddet slår av sig självt för gott efter helt vanliga saker, och specen säger inte det koden gör.

**Vad ändrades.** Låser ett av sajtens egna spel musen går webbvisningen till helskärm på samma tryck, där Chrome och Edge lämnar
ut Ctrl+W. Den som lämnar helskärmen får vara i fönstret, också nästa gång. Webbläsaren frågar nu också före stängning när en
Ctrl är nere på en sida som har haft musen låst.

**Spec-id som berörs.** SPEC-7.2.4 och SPEC-7.2.15 (ändrade), SPEC-11.3.7 och SPEC-11.3.9 (lästa mot).

**Risk.** Den som drabbas är spelaren: fliken stängs mitt i spelet, eller en helskärm som ingen bad om och ingen förklarar.

**Fynd.**
1. *Medel, måste rättas:* **skyddet stängs av utan att användaren har valt det.** Varje slut på helskärmen räknas som att användaren
   lämnade den (`viewer.mjs:1205`), men Chrome avslutar den också själv. Prövat: F5 under låset och Avbryt i frågan, eller Ctrl+T i
   spelets meny och tillbaka. Båda gav `vy-window = 1`, och efter F5 låste också nästa besök musen i ett fönster. *Minns valet bara när
   helskärmen inte föll av webbläsarens fråga eller av att fliken doldes.*
2. *Medel, måste rättas:* **SPEC-7.2.15 motsäger sig själv och koden.** Escape, W, T och N begärs enligt texten bara i en helskärm
   "som användaren gick till med webbvisningens knapp". Koden gör det också i den nya (`viewer.mjs:560`), och det är hela poängen.
   Och "ingen sida kan det", här och i SPEC-11.3.9, stämmer inte längre rakt av: spelet väljer när det låser musen. *Skriv in båda.*
3. *Medel, måste rättas:* **den nya frågan har inget prov.** Meningen om Ctrl i SPEC-7.2.4 ändrades utan att något prov ändrades, och
   inget prov trycker Ctrl och W. För hand fungerar den: Escape, sedan Ctrl+W, och Chrome frågar. *`asksToLeave` finns redan i
   `served.mjs:542`: håll Ctrl efter Escape, och släpp den igen.*
4. *Medel, måste göras:* **ingen hel körning är visad.** Loggen jag fick slutar före de två sista nya proven och har ett rött ("the next
   Escape reached the page", `served.mjs:662`). Det rör inte helskärmen och kan vara den belastade maskinen, men det är inte visat.
5. *Medel, bör rättas:* **ingen säger hur man kommer ut.** Raden säger bara att Escape släpper musen (`viewer.mjs:549`). Nästa Escape går
   till spelet, och kvar syns bara ☰. På mina bilder visade inte heller Chrome något. Vägarna finns: håll Escape, F11, eller ☰
   och "Lämna helskärm". *Lägg till några ord i raden när webbvisningen gick dit själv.*
6. *Litet:* minnet är ett för hela sajten. Den som går till helskärm med knappen på någon sida, också under ett konto, och sedan
   lämnar den får inget skydd i spelen (`viewer.mjs:1205`, läst).
7. *Litet:* webbvisningens eget lås räknas inte som att sidan "har haft musen låst" (`viewer.mjs:693`), fast SPEC-7.2.4 säger så.
8. *Litet:* gammal text: `viewer.mjs:713` ("Without the lock nothing is asked"), `vy-webb.mjs:1391`, `hotanalys-webbvisning.md:465`,
   `docs/webb/W4.md:191` och `docs/webb/W6.md:42`. Hotanalysen bör säga att en sida nu kan utlösa helskärm.

**Det som höll.**
- **Konton är undantagna.** Webbvisningen visar kontons sidor bara under `/~konto/`, och där är `own` falskt. Kontots egen värd har
  ingen webbvisning (läst i `vy-serve`).
- **Trycket räcker.** Helskärmen kom vid varje lås jag prövade, och låset satt kvar. Säger webbläsaren nej går spelet vidare i
  fönstret (läst). Tangenterna tas när helskärmen kommer efter låset: spelet fick Ctrl+W och ingen fråga kom.
- **Ingen blir fast.** Escape strax efter låset släpper musen. Hållen Escape och F11 lämnar helskärmen, och det minns den rätt.
- **Omladdning och länkar** utan fråga sätter inte minnet fel.
- **Frågan fastnar inte:** släpps Ctrl medan den står frågas inget nästa gång.
- **Pekskärm och handkontroll:** det egna låset går aldrig till helskärm, och en handkontroll ger inget tryck som låser (läst).

**Bevis.** `pad.mjs` 19 av 19, `spec_trace.py` 469 av 469. Fyra egna körningar i Chrome 159 på Linux med riktiga tangenttryck.
`pad.mjs` prövar bara villkoret, inte webbläsaren. **Inte prövat:** Windows och Mac, där övergången till helskärm kan ta fokus
och därmed låset, Edge, en sida under ett konto i webbläsaren, och hela `browser.mjs`.

**Nya beroenden.** Inga. **Hotbild.** Ändrad, se fynd 8. **Rekommendation.** Merge efter 1 till 4, helst också 5.

## Uppföljning (byggagenten, 31 december 2026)

1. När webbläsaren själv lämnar helskärmen, för sin egen fråga eller för att en annan flik visas, sparas ingenting. Prov i `served.mjs`.
2. SPEC-7.2.15 säger det koden gör: Escape, W, T och N begärs också i den helskärm som kommer med låset, och ingen sida har något
   sätt att be om helskärm. SPEC-11.3.9 handlar om Vy:s fönster och är orörd.
3. Prov: en Ctrl på en sida som har haft låset ger frågan, och utan Ctrl kommer ingen.
4. Hela sviten körs av byggservern på en egen maskin; sammanslagningen väntar på den.
5. Raden överst säger "Håll den nere för att lämna helskärmen." när Escape är webbvisningens. Sett med riktiga tangenttryck.
6. Valet gäller den sida där det gjordes, inte hela sajten.
7. Det egna låset räknas i `hadLock`.
8. Kommentarerna, hotanalysen och W6 är rättade. W4 är etappens egen text och står kvar.

Efter granskningen: ägaren fick fliken stängd i helskärm med det som låg ute. Prövat på nio sätt (`tangenter.mjs`): det hände med
knappen när musen inte var låst, och alltid i den helskärm som F11 ger. I helskärm håller webbvisningen nu alltid i W, T och N, och
efter F11 tar sidan helskärmen vid nästa tryck.

Inte prövat: Windows, Mac och Edge. Tar övergången till helskärm låset där, låser nästa klick musen igen, i helskärm.

## Andra omgången (granskaren, 31 december 2026)

Granskad commit: **449adc89**, allt efter c15d2454. **Dom.** Inte godkänd än: slå ihop efter 9 till 12 och en grön hel körning. Den nya
regeln fungerar, och de första fynden är rättade. Men en stängd flik i helskärm finns kvar, och helskärmen kan komma tillbaka.

9. *Medel, måste rättas:* **F11 skyddar inte den som en gång har lämnat helskärmen.** Valet läses när sidan öppnas (`viewer.mjs:579`), men
   F11 räknas bara om den trycks på just den sidan (rad 1219). Prövat: gammalt val, sidan öppnad i F11, ett klick, Ctrl+W: fliken
   stängdes utan fråga. Så blir det för den som trycker F11 på startsidan och sedan går till spelet. *Är webbläsaren redan i
   helskärm när sidan öppnas: räkna det som F11.*
10. *Medel, måste rättas:* **helskärmen kommer tillbaka om man trycker på något direkt.** Valet gäller först efter 0,3 s (`viewer.mjs:1231`).
    Prövat: F11 ut ur spelet och en tangent strax efter gav helskärm igen, och inget val sparades. Provsidan låser på varje tangent; ett
    spel som låser på klick gör detsamma vid ett klick. *Låt valet gälla genast, och ta tillbaka det om det var webbläsaren.*
11. *Medel, måste avgöras:* **på en Mac gör ändringen ingen nytta, och kan ge en främmande sida hela skärmen.** Där stänger Cmd+W fliken, inte
    Ctrl+W. Och `display-mode: fullscreen` (rad 578) gäller troligen också den gröna knappens helskärm, där adressraden syns. Då tar
    första trycket på vilken sida som helst, också under ett konto, bort adressraden. Läst, inte prövat. *Gå aldrig dit själv på en Mac.*
12. *Medel, måste rättas:* **texten stämmer inte på fyra ställen.** SPEC-7.2.15 säger att bara knappen häver valet, men F11 gör det också. Den
    nämner inte att W, T och N släpps när raden frågar och när sidan har stannat. "Aldrig för en sida under ett konto" behöver "utom
    efter F11", och `hotanalys-webbvisning.md:467` säger fortfarande "aldrig".
13. *Medel, bör rättas:* **ett val kan glömmas en gång.** Döljs sidan medan helskärmen är kvar räknas nästa gång man lämnar den som
    webbläsarens (`viewer.mjs:1223`), och nästa lås tar tillbaka den. Prövat med en låtsad händelse. På Windows kan Alt+Tab ge den.
14. *Litet:* `docs/webb/README.md:163` lovar för mycket: "aldrig" gäller inte före första trycket efter F11. Ctrl+W med 0,03 s emellan
    stängde fliken. `tangenter.mjs` väntar 0,12 s och ser det inte.
15. *Litet:* `tangenter.mjs` lämnar kvar sin server efter varje körning.

**Svar på frågorna.** (a) Nej, se 12. (b) Ingen blir fast: hållen Escape, F11 och knappen lämnar alltid. Men se 10 och 13. (c) Nej: när sidan
stannar släpps W, prövat, och då stänger Ctrl+W fliken. När raden frågar hålls bara Escape (läst). (d) Inte i Chrome på Linux: låset
gav ingen helskärm, och först efter F11 och ett tryck kom den. På en Mac troligen ja, se 11.

**Bevis.** `tangenter.mjs` 9 av 9, `pad.mjs` 19 av 19, `spec_trace.py` 469 av 469, och 17 egna fall med riktiga tangenter. Kontosidan var
sajtens provsida med ett kontos adress. F5 med Avbryt och en annan flik sparar inget längre. **Inte visat:** en hel grön körning.
Den nya loggen har samma röda prov som förra gången ("the next Escape reached the page") och slutar före de nya proven.

## Uppföljning av andra omgången (byggagenten, 31 december 2026)

9. En sida som öppnas i F11:s helskärm räknar den som ett nytt val. Prov i `tangenter.mjs` ("left once, then in F11").
10. Valet gäller genast, och tas tillbaka efter 0,3 s om det var webbläsaren som lämnade.
11. På en Mac går webbvisningen aldrig till helskärm själv.
12. SPEC-7.2.15 och hotanalysen säger det koden gör, på alla fyra ställena.
13. Visas fliken igen i samma helskärm glöms att den var dold.
14. README säger att det gäller från det första trycket efter F11.
15. Provet stänger sin server.

Fynd 4: provet med nästa Escape väntade 0,2 s på en bild, och på en belastad maskin kommer den senare. Nu väntar det tills bilden är
ritad, högst fem sekunder. Den gröna körningen av hela sviten är byggserverns.
