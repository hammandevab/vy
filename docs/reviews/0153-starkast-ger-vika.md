# Granskning 0153 – de starkaste ger vika, volym per flik och mono

Granskat: `41988ce..c86fdb3`. Jag skrev inte koden.

**Vad ändrades.** Ryms inte summan sänks ett tak över varje röst (`ceiling.rs`) i `snd_play` och ljudlistan; begränsaren
håller resten. Nytt är också volym per flik, mono, att en placerad röst alltid hörs i båda högtalarna, en engångsvisning
av lyssningssättet och samma val i webbvisningen.

**Spec-id som berörs.** SPEC-11.3.6 och SPEC-11.3.15. Bilaga F och M är orörda.

**Risk.** Musik kan sänkas mer och längre än förut, och en nedvriden flik smäller till vid fokusbyte. Ingen väg till panik,
överspill eller utslag över klientens ljudstyrka hittades.

**Fynd, efter allvar.**

1. **Korta ljud genom `snd_play` sänker musiken i stället för sig själva** (`lib.rs:886`). När taket sätts läses varje rösts
   *kommande* 5 ms, och ljud som tagit slut är redan borta. Musiken räknas då som starkast. Kört, sex klick på 2 ms: musiken
   ligger på −15,4 dB i 50 ms och −6 dB efter 200 ms. Förut −15 dB som mest och −1 dB efter 200 ms. Smällar som
   klingar av på 3 ms ger −9,4 dB. Samma ljud i en lista ger 0 dB efter 10 ms. Det drabbar sidor med ABI 1.3.
2. **En röst fastnar nedvriden efter `skip`** (`lib.rs:768`). Taket tas bort men rösterna behåller sin sänkning, och ingen
   ser till dem så länge summan ryms. Kört: ett ljud som ska ge 15 000 låg på 2 270 (−16 dB) i de två sekunder jag mätte.
   Det händer när utgången stannar eller byts mitt i en smäll.
3. **En nedvriden flik hörs starkt vid fokusbyte** (`lib.rs:853`). Volymen glider mot 100 % när ingen flik hörs, och står still
   i tystnad. Kört, slinga på 10 % (1 600): 4 528 när fokus försvinner och 10 427 när det kommer tillbaka. En ny smäll
   i en flik på 10 % efter flikbyte: 14 159. Mono glider likadant in under de första 21 ms.
4. **En tyst fliks lista stör den som hörs** (`lib.rs:877`, `stage.rs:818`). `loudest` nollas inte när en lista slutar
   räknas. Kört: flik 1 lämnad med en full röst, 24 svaga ljud i flik 2: musiken låg fast på −13,5 dB i stället för 0.
5. **En stark ekosvans sänker det som spelas nu** (`ceiling.rs:104`). Ekot lyder inte taket, så rösterna sänks om och om igen.
   Kört, sex smällar med fullt eko på 4 s: musiken ligger på −10 till −17 dB
   i 350 ms efter smällarna, förut −5 till −14 dB. Med eko 0,3: högst −1,8 dB.
6. **Blandningen beror på bitarna när volymen ändras i tystnad.** Kört: samma 240 prover hela eller i tior gav 7 646 mot 9 501.
   Samma orsak som fynd 3.
7. **Specen lovar mer än koden gör.** SPEC-11.3.15 säger att lyssningssättet visas en gång; `is_chosen` (`lib.rs:756`) hoppar över
   det för den som har valt eller vars enhet är hörlurar. Läst. "Det som är svagare ändras inte" faller i fynd 1, 4 och 5.
8. **Hjulet på en styrplatta gör ofta inget** (`shell.rs:5676`): steg under 2 pixlar avrundas till noll var för sig. Läst.
9. **Mer förvrängning strax över taket** (`ceiling.rs:26`): upp till 10 % över får begränsaren ensam, nu med 5 ms hållning.
   Kört, 40 Hz: 1,0 % mot 0,1 % förut. Långt över är den lägre än förut.
10. **Luckor i testerna.** 5 av 18 mutationer överlevde: fynd 2:s väg (`skip` utan återställning), nytt ljud under taket, tystad
    fliks röster i `loudest`, taket för en lista på väg ut och `has_places`. Fem till fångas bara av bitsummorna. Hjulet,
    engångsvisningen och webbens volym och mono har inget test.

**Bevis.**

- 1 400 slumpade fall (två flikar, listor, eko, byten, tystning, volym, mono), vart och ett i tre styckningar, med
  överspillskontroll: högsta prov 16 384, ingen panik. Utan tystning och volym är bitarna lika hur blandningen än tas (300 fall
  per sort). Efter tystning av en lista skiljer de sig, som före ändringen (känt sedan 0152).
- En summa som ryms är orörd (svitens egna tester och läsning). Taket släpper efter tysta och slå på (kört). Långa smällar: musiken 0 till −0,2 dB efter 10 ms.
- Anteckningens tabell: riktningen stämmer för långa ljud. Fyra basljud gav −12 dB förut och 0 till −0,3 nu; brus gav −2,8 till −3,6.
  Exakta tal gick inte att upprepa, för receptet står inte där. Korta ljud saknas i den. SDK-guidens löfte
  (`docs/SDK.md:505`) gäller inte `snd_play` förrän fynd 1 är rättat.
- Kostnad: värsta fallet 33 % mot 30–32 % med förra koden, på en belastad maskin. Ingen ny väg att ta tid sågs.
- `vy-audio` 57 av 57. Tokens för `vy-shell` räknade för hand: 395 828 av 400 000.
- **Inte kört:** `vy-shell`, `vy-cli`, webbvisningen, Windows, macOS och riktig ljudutgång. Tangenterna är lästa: Ctrl+Skift
  och komma eller punkt tas bara medan ljudmärket syns och inte under muslås; hjulet bara över märket.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad: ingen import berättar volym, mono eller lyssningssätt.

**Rekommendation.** Inte merge än. Rätta 1–4 med ett test för varje, och avgör 5 och 7. Resten kan vänta.
