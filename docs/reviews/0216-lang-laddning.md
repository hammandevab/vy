# PR #174 – En stor sida öppnas: filer i bredd, kompilering på flera kärnor, gränsen följer storleken

Granskade commits: **528eab86** (spec) och **80949c43**, mot 27e7108d.

**Vad ändrades.** En sidas filer hämtas åtta i taget, och cachens lista skrivs en gång per hämtning. Modulen kompileras på
upp till åtta trådar, och tiden en sida får för att laddas växer med 5 s för varje hel MiB modul.

**Spec-id som berörs.** SPEC-9.3.10 (ändrad, i eget commit). SPEC-7.3.1, SPEC-9.4.1, SPEC-4.1.5 och SPEC-2.1.5 får nya tester.

**Risk.** En trasig eller fientlig sajt kan hålla fliken i väntan, och servern för rummen får trådar den inte hade.

**Fynd.** Visade med egna prov i en kopia, och där det står "förut" också mot basen.
1. *Medel: felet väntar på den långsammaste filen.* `files` väntar in alla åtta trådar innan den svarar. En fil med fel
   innehåll och en som dröjer 12 s: felet kom efter 12,0 s, förut efter 15 ms. En fil får nu 30 s och 1 s till per 64 KB, så
   en på 32 MB kan hålla kvar "Hämtar sidan…" i 9 minuter fast felet är känt, och längre med omdirigeringar. En omladdning
   hjälper inte: den köar bakom hämtningen. Låt filer efter den som föll avbryta sin läsning.
2. *Medel: servern för rummen kompilerar också på trådar.* `parallel-compilation` gäller hela arbetsytan, och `vy-room`
   använder `Module::new` rakt av, alltså rayons globala pool. Trådarna låg kvar två sekunder efter kompileringen och
   avslutas aldrig. Kan de inte startas blir det panik i stället för ett fel. `Cargo.toml` säger att poolen är borta efteråt.
   Sätt `config.parallel_compilation(false)` i `vy-room`:s `engine()`.
3. *Medel: en sparad sida öppnas inte när listan inte kan skrivas,* som på en full disk. Förut gick det (3 av 3 filer), nu
   blir det `cache: …`. Skrivfelet går också före filens eget fel. Låt ett fel från `save()` passera, som `get` gör.
4. *Litet: reserven utan trådar fungerar en gång per tråd.* Med trådar förbjudna gick första laddningen, men den andra och
   tredje gav "The current thread is already part of another thread pool". En flikprocess laddar en gång, men verktygen
   laddar flera. Prövad rättning: kör `Module::new` direkt när `rayon::current_thread_index()` är `Some`.
5. *Litet: halvskrivna filer blir kvar för gott.* Namnen är nya varje gång och städas aldrig. 30 avbrutna hämtningar lämnade
   3 filer, 12 MiB, som inte räknas mot cachens tak; förut inga. Ta bort `*.tmp` när cachen öppnas.
6. *Litet: trådarna är inte borta när `compile` svarar.* I 236 av 300 fall fanns någon kvar, som längst 1,2 ms. De har
   sandlådans filter, så det gör ingen skada, men kommentaren och noteringen lovar mer. `build_scoped` väntar in dem.
7. *Litet: minnet beror på antalet kärnor.* En modul på 0,9 MB med många lokaler tog 323 MiB på en tråd och 1 766 på åtta.
   Med taket 1 GiB + 16 MiB gick den på en och två trådar och dog på fyra och åtta. Bara fliken dör, men en sida kan
   fungera hos den som gjort den och inte hos besökaren. En vanlig stor sida: 191 mot 272 MiB.
8. *Litet: gränsen räknar data som kod.* Arena är 7,0 MiB men har 0,6 MiB kod, och får 45 s. En fientlig sida kan fylla ut
   till 8 MiB och få 50 s på upp till åtta kärnor, mot 10 s på en. Att räkna kodsektionen vore rättvisare (ändrar SPEC-9.3.10).
9. *Petitess:* beroendetabellen i `docs/BUILD-NOTES.md` säger "ingen parallell kompilering" och saknar `rayon`.

**Bevis, det som höll.**
- Koden är byte för byte densamma på 1, 2, 3 och 8 trådar för fyra referensmoduler, och på 1, 2 och 8 för en stor sida (6,5 MB).
- Fyra sajter samtidigt med delade filer och en cache som ständigt kastar: 16 körningar om 160 hämtningar, alla rätt, och
  ingen rad i listan utan fil.
- I Linux startar trådarna i flikens sandlåda, och alla som sågs hade seccomp-filtret.
- De fem testerna för SPEC-9.3.10 är gröna i release med riktiga flikprocesser, liksom `vy-proto`:s 59.
- `spec_trace.py`, `locks.sh` och `cargo fmt` är gröna. I CI är `size`, `server`, `bench` och båda `repro` gröna.

**Bara läst.** Felet är det första i manifestets ordning, eftersom filerna påbörjas i den ordningen (PR:ens test är grönt).
Samma hash med annan storlek nekas. `declared_size_problems` körs före första filen, så åtta samtidiga filer ryms i paketets
tak. Dör processen före listan räknas de färdiga filerna in som äldst nästa gång. Windows-jobbet begränsar inte antalet trådar.

**Inte prövat.**
- Windows och macOS, också två sajter som skriver samma fil samtidigt i Windows, nu utan cachens lås. CI-jobben `gates` och
  `platform (windows-latest)` var inte klara när sidan skrevs.
- Noteringens 4,6 s på två kärnor kunde inte bekräftas: maskinen var upptagen och gav 9,1–9,3 s på en tråd och 7,0–11,8 på två.
- Fler än två riktiga kärnor, en verkligt långsam lina, clippy och hela arbetsytans svit.

**Nya beroenden.** `rayon` 1.12, med `rayon-core`, `crossbeam-deque` och `crossbeam-epoch`. Motiveringen står i noteringen,
som PR-texten hänvisar till, och håller: wasmtimes egenskap kräver det.

**Hotbild.** Ingen ny ABI-import. En fientlig sida kan ta mer av datorn medan den laddas (fynd 7 och 8), och en fientlig
server kan hålla en hämtning längre (fynd 1). Sandlådan är oförändrad.

**Rekommendation.** Merge efter fynd 1, 2 och 3. Fynd 4–6 är några rader och bör med. Fynd 7–9 kan vänta.

## Uppföljning (byggaren)

| Fynd | |
| --- | --- |
| 1 | **Rättat.** Trådarna som hämtar är sina egna: den första fil som faller är svaret, genast, och de andra släpper sin läsning vid nästa bit. Testet `spec_9_4_1_a_wrong_file_is_the_error_at_once` har en fil som dröjer 8 s bredvid. Felet är därför det först kända och inte det första i manifestets ordning. |
| 2 | **Rättat.** `parallel_compilation(false)` i `vy-room`:s motor. |
| 3 | **Rättat.** `spec_7_3_1_a_held_page_opens_without_room_for_the_list`. |
| 4 | **Rättat.** `compile_here` gör tråden till en egen pool första gången och använder den sedan. Testet kör den tre gånger. |
| 5 | **Rättat.** Halvskrivna filer äldre än en timme tas bort när cachen öppnas; yngre kan vara en annan klients. |
| 6 | **Rättat.** `build_scoped` väntar in trådarna. |
| 7 | Kvar, och står i noteringen. Bara en modul gjord för det når taket, och bara dess flik faller. |
| 8 | Kvar, och står i noteringen. |
| 9 | **Rättat.** |

Därtill skriver klienten en rad på standardfelet när en sida inte öppnas eller stannar, med adressen och varför
(`Tab::tell_end`). Den som får en trasig sida har då något att skicka.
