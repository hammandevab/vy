# Grafik 3 – gubbarna

Grenen `grafik3`, ovanpå `arena8`. Ägaren efter Grafik 2: "Gubbarna är inte alls uppgraderade
grafikmässigt på något sätt". Steg 2 hade bara gett fingrarna slipade kanter. Nu är figurerna
gjorda om: kroppar, ansikten, kläder och utrustning, olika för de två lagen. Allt är
`models::figure_part`; inget annat i sidan, och inget i ABI:t eller klienten, är ändrat.

## Vad som är ändrat

- **Kropparna** är rundare: höfter, bröst och skuldror med fler ringar och 14–16 hörn runt (förut
  8–12), bröstet lite framåt, axlarna rundade, en krage vid halsen.
- **Ansiktena**: ett huvud med käke och haka framför halsen, ögon med vita och färgade iris,
  ögonlock, ögonbryn, en näsa, läppar och öron. Ögonen ligger djupare under pannan, kinderna och
  käken är en aning mörkare.
- **Det blå laget**: marinblå uniform, svart skyddsväst med plattor fram och bak, ett band om
  midjan, axelremmar, tre magasinsfickor och en ficka ovanför, en radio med antenn på vänster
  sida, en blå märkeslapp; knäskydd, svarta handskar och kängor, hölster med pistolkolv på höger
  lår, kort hår. Hjälmen är svart, med skenor på sidorna, hakrem och ett fäste framtill.
- **Det röda laget**: roströd jacka med uppkavlade ärmar (bara underarmar), ljusbruna byxor, en
  bröstsele av brun kanvas med fyra fickor och korsade remmar till en packning på ryggen, en röd
  halsduk lindad om halsen, ett rött band om armen och en röd stickad mössa; bruna handskar och
  kängor. Hjälmen är ljusbrun.
- **Byxor och kängor**: en benficka fram på låren, kängor med rundad tå, snören och tjock sula
  med klack.
- **Skuggning i färgerna** (`shade`): det som vetter nedåt är något mörkare, och i veck och
  vrår (under armarna, vid grenen, under bandet om midjan, under hjälmkanten) mörkare än så.
  Klienten belyser figurerna men har inget för skuggan mellan deras delar.

Sidorna har samma mått och leder som förut, så rörelserna, träffytorna och armarna i bild är
oförändrade. Lagens färger är tydligare olika: blått mot rött och ljusbrunt.

## Vad det kostar

- Bränsle: den dyraste bilden i fallen 74 % (`-mvp`, förut 70 %): figurerna har fler hörn att
  rita. Att bygga en del tar högst omkring 2 miljoner bränsle, i bilderna innan rummet.
- Att rita: högst 76 % (förut 75 %).
- Reglernas exempel `moment` har fått valet `helmets` (alla bär väst och hjälm), för att se
  hjälmarna i en förhandsvisning.

Alla Arenas guldbilder med figurer är ritade om.

## Efter granskningen

Granskningen (`docs/reviews/0062-grafik-3.md`) rekommenderade merge och hade tre små fynd. Alla är
rättade, och granskarens tester är gröna och inte längre ignorerade.

- **Fynd 1, det röda lagets remmar.** Remmarna går nu platt över axlarna och ned längs ryggen till
  packningen, i stället för att vara vridna kring fel axel.
- **Fynd 2, klacken.** Klacken är lika bred som sulan, så ingen av dess sidor ligger i kängans plan.
- **Fynd 3, hjälmen.** Hjälmens kant ligger 6 mm högre, över brynen, så ögonen syns. Hakremmen går
  längs kinden ned till käken; biten under hakan, som såg ut som skägg, är borta. Det nya fallet
  `arena-1280x800@1-hjalmar` visar en lagkamrat med hjälm på nära håll.
- **Smått.** Läpparna ligger utanför huden, så ingen skåra syns. Håret och mössan skuggas som resten.
  Snörena ligger på vristen framför skaftet. `slab_at` är borta: det heter `bevelled` överallt.
  Händerna är som förut.
