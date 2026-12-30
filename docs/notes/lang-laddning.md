# När en stor sida tar för lång tid att öppna

Gren `lang-laddning`. Skrivet av byggagenten.

## Vad som hände

En stor sida öppnades på två sekunder i en webbläsare och inte alls i klienten: fliken sa "Sidan stannade". Tre saker låg
bakom, och alla växer med sidan.

| Sak | Så var det | Så är det |
| --- | --- | --- |
| Kompileringen | en tråd: 8,4 s för en modul på 6,6 MB, och flikens gräns var 10 s för allt | upp till åtta trådar: 4,6 s på två kärnor |
| Gränsen | 10 s för alla | 10 s och 5 s till för varje hel MiB modul (SPEC-9.3.10) |
| Hämtningen | en fil i taget: 750 filer från en server på andra sidan Atlanten tog 63 s, mest väntan | åtta i taget |
| Klientens lista över sparade filer | skrevs om för varje fil, också när sidan låg sparad: 750 gånger | skrivs en gång |

Andra gången sidan öppnas behövs ingen kompilering: koden ligger sparad (SPEC-13.1.4).

## Hur

- `vy_runtime::compile_cache::compile` lägger sidans funktioner på maskinens kärnor med wasmtimes egen
  `parallel-compilation`. Trådarna finns bara medan det pågår: sidan körs på en tråd, som förut. Koden som kommer ut är
  samma byte för byte hur många trådarna än var (`spec_2_1_5_the_code_does_not_depend_on_the_threads`), så cachen och det
  sidan gör beror inte på maskinen. Går det inte att starta trådar görs allt på den som finns.
- `vy_proto::files` hämtar modulen och resurserna. Den fil som faller först är felet, och svaret kommer genast: de
  andra släpps där de är, och det frågas inte efter fler. En fil som nämns två gånger hämtas en gång. Filerna läses, kontrolleras och skrivs utan
  att cachen är låst.
- En fil får längre tid på sig ju större den är: 64 KB i sekunden utöver de 30 sekunder varje fråga har. Åtta filer delar på
  en långsam lina, och en fil på 8 MB skulle annars kunna få för kort tid där den förut räckte.
- Fliken säger "Gör sidan klar…" när allt är hämtat och sidan kompileras.

## Nytt beroende

`rayon` (med `rayon-core`, `crossbeam-deque` och `crossbeam-epoch`). Det är vad wasmtime delar upp arbetet med: egenskapen går
inte att slå på utan det, och wasmtime ger ingen väg att lägga dit något eget. `vy-runtime` nämner det självt bara för att
bestämma hur många trådarna är och när de slutar.

## Mätt

- Minnet: 183 MB på en tråd, 207 på fyra, 333 på sexton, för modulen på 6,6 MB. Taket är sidans `memory_max` och 1 GiB.
- Wasmtimes enklare registerfördelning kompilerar på 5,6 s med en tråd, men ger 36 MB kod i stället för 22. Den är inte vald:
  trådarna ger mer, och koden blir lika snabb som förut.

## Inte prövat

Windows och macOS med mer än två kärnor. Att trådar får startas i flikens sandlåda är prövat på Linux; i Windows sätter jobbet
ingen gräns för trådar.

## Efter granskningen (0216)

- Servern för rummen (`vy-room`) kompilerar på tråden som frågar. Wasmtimes egen väg vore en pool för hela processen.
- En sida som finns sparad öppnas också när cachens lista inte kan skrivas, och halvskrivna filer städas efter en timme.
- Klienten skriver en rad på standardfelet när en sida inte öppnas eller stannar: adressen och varför.
- Kvar: minnet följer antalet kärnor för en modul som är gjord för det, och gränsen räknar modulens data som kod.
