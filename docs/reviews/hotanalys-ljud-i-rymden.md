# Hotanalys: ljudlistan och ljud ur paketet (förslag, ABI 1.10)

Hör till utkastet `docs/notes/ljud-1.10-utkast.md`. Inget av det är byggt: testerna sist är de som ska finnas
innan importerna gör det. Hotanalysen för ABI 1.3, `hotanalys-ljud.md`, gäller som förut.

## Vad

Två nya importer. `snd_open` gör ett ljud av en QOA-fil i paketet, och klienten avkodar den. `snd_scene` lämnar
sidans hela ljudläge: lyssnaren och högst 256 röster med plats, slinga och styrka. Listan gäller tills nästa
kommer, så en sida kan låta utan att köra.

## Vem kan missbruka

- **En sida med en trasig eller elak ljudfil.** Klienten har hittills inte tolkat något ljudformat. Avkodaren
  ligger i processen som har fönstret, och filen är sidans egen.
- **En flikprocess som är övertagen.** Den kan skicka listor och hänvisa till resurser som inte finns.
- **En sida som vill göra klienten långsam.** 256 röster, alla i ny takt, alla flyttade i varje frame, och
  slingor om ett enda prov.
- **En sida som vill låta när den inte ska**: innan ett tryck, i en dold flik, eller för evigt.
- **En sida som vill veta något om användaren**: om den hörs, om hörlurar är inkopplade, hur snabb datorn är.
- **En sida som vill skrämma eller skada**: högsta styrka rakt i ett öra.

## Hur begränsas det

- **Avkodaren kan inte misslyckas.** Filens form prövas en gång när den öppnas: varje frames plats är given av
  filens början. Efter det ger vilka byte som helst ett prov inom 16 bitar. Ingen `unsafe`, inget minne som
  beror på filen.
- **Fönstret tar inte emot någon fil från flikprocessen.** Det har redan haft paketet när det laddade sidan
  och prövade hashen, och flikprocessen säger bara vilken resurs. Fönstret prövar numret och formen själv.
- **Fönstret prövar varje lista igen**: antal, intervall, ändliga tal, ljud som finns, trycket, och högst
  åtta listor per frame.
- **Arbetet har ett tak som inte beror på listan.** Högst 64 röster hörs, högst 16 får eget filter och resten
  delar ett. De som inte hörs kostar en addition per block. En slinga är minst 64 prover.
- **Tryck, fokus och tystnad** som SPEC-F.2.5, SPEC-F.2.6 och SPEC-F.2.8, och märket i fliken står så länge något
  i listan ljuder. En sida som lämnas, laddas om eller stannar förlorar listan.
- **Skillnaden mot 1.3:** listan går vidare ohörd när sidan inte hörs, och hörs igen när användaren kommer
  tillbaka. Det är samma flik som användaren själv valde, efter ett tryck i den, och Ctrl+M tystar den som förut.
- **Svaren beror bara på sidans egna anrop.** Vilka röster som valdes bort, om en flik hörs, hörlurar eller
  högtalare och hur långt en röst har kommit går inte att fråga om.
- **Styrkan** hålls som i dag: summan av allt går genom samma begränsare, efter örats filter.

## Test som bevisar begränsningen

| Begränsning | Test som ska skrivas |
| --- | --- |
| Vilka byte som helst går att öppna och avkoda | en fuzz-körning och `spec_m_2_*` i vy-audio |
| Formen, resursen och kvoten i ordning | `spec_m_2_*` i vy-runtime |
| Varje fält utanför sitt intervall nekas utan att något ändras | `spec_m_3_*` i vy-runtime och vy-ipc |
| Fönstret nekar en lista utan tryck eller med ett ljud det inte har | `spec_m_3_*` i vy-shell |
| Den dyraste listan ryms i taket | ett eget mått i `bench` |
| Samma svar hörd, ohörd, tystad och utan ljudenhet | `spec_m_3_*` i vy-shell |
| Aldrig över klientens ljudstyrka | `spec_m_4_*` i vy-audio |
