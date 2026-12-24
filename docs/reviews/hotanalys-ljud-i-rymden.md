# Hotanalys: ljudlistan och ljud ur paketet (ABI 1.10)

Bilaga M i `SPEC.md`. Hotanalysen för ABI 1.3, `hotanalys-ljud.md`, gäller som förut.

## Vad

Två nya importer. `snd_open` gör ett ljud av en QOA-fil i paketet, och klienten avkodar den medan den spelas.
`snd_scene` lämnar sidans hela ljudläge: lyssnaren, ekot och högst 256 röster med plats, slinga och styrka. Listan
gäller tills nästa kommer, så en sida kan låta utan att köra.

## Vem kan missbruka

- **En sida med en trasig eller elak ljudfil.** Klienten har förut inte tolkat något ljudformat. Avkodaren
  ligger i processen som har fönstret, och filen är sidans egen.
- **En flikprocess som är övertagen.** Den kan skicka listor och hänvisa till resurser som inte finns.
- **En sida som vill göra klienten långsam.** 256 röster, alla med ny takt och ny plats i varje frame, slingor om
  några få prov, nya ljud mitt i stora filer, och röster som väntar på varandra i kedja eller ring.
- **En sida som vill låta när den inte ska**: innan ett tryck, i en dold flik, eller för evigt.
- **En sida som vill veta något om användaren**: om den hörs, om hörlurar är inkopplade, hur snabb datorn är.
- **En sida som vill skrämma eller skada**: högsta styrka rakt i ett öra.

## Hur begränsas det

- **Avkodaren kan inte misslyckas.** Filens form prövas en gång när den öppnas (SPEC-M.2.3): varje frames plats är given
  av filens början. Efter det ger vilka byte som helst ett prov inom 16 bitar. Ingen `unsafe`, och minnet per röst
  är detsamma vad filen än säger om sin längd.
- **Fönstret tar inte emot någon fil från flikprocessen** (SPEC-M.3.9). Det har själv haft paketet när det laddade
  sidan och prövade hashen, och flikprocessen säger bara vilken resurs. Bara filer med rätt form behålls.
- **Listan prövas med samma kod på båda sidor** (`vy_abi::scene`): antal, intervall, ändliga tal. En lista som
  bryter mot fälten stoppar flikprocessen som ett annat trasigt meddelande. Trycket prövar fönstret mot det det
  själv har lämnat, och en röst vars ljud inte finns eller inte räcker är tyst.
- **Arbetet har ett tak som inte beror på listan.** Högst 64 röster räknas ut, och de som inte hörs kostar en
  handfull räkneoperationer per 5 ms. En slinga är minst 64 prover, högst åtta gånger per 5 ms letas en plats
  långt in i en fil upp, röstens egen eller slingans början, och högst 64 röster som lämnat listan tonas ut samtidigt. Ingenting av det körs i flikens
  eller fönstrets tråd. Listans byte och filens frames debiteras sidan i bränsle.
- **Tryck, fokus och tystnad** som SPEC-F.2.5, SPEC-F.2.6 och SPEC-F.2.8, och märket i fliken står så länge något
  i listan ljuder. En sida som lämnas, laddas om eller stannar förlorar listan.
- **Volym, mono och lyssningssätt** är klientens och syns i dess egen yta. Ingen import berättar dem. Volymen går inte
  över klientens egen ljudstyrka.
- **Skillnaden mot 1.3:** listan går vidare ohörd när sidan inte hörs, och hörs igen när användaren kommer
  tillbaka (SPEC-M.3.7). Det är samma flik som användaren själv valde, efter ett tryck i den, och Ctrl+M tystar den som
  förut. En lista som inte hörs håller inte ljudutgången öppen,
  och inte heller en röst som aldrig kan börja.
- **Svaren beror bara på sidans egna anrop** (SPEC-M.3.8). Vilka röster som valdes bort, om en flik hörs, hörlurar
  eller högtalare och hur långt en röst har kommit går inte att fråga om.
- **Styrkan** hålls som i dag: summan av allt går genom samma begränsare, efter örats filter och ekot.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Filens form till sista byten; vilka byte som helst i resten går att avkoda | `spec_m_2_3_*` i vy-abi och vy-audio |
| Resursen, formen och kvoten i ordning | `spec_m_2_2_open_refuses_in_order` i vy-runtime |
| Varje fält utanför sitt intervall nekas utan att något ändras | `spec_m_3_2_*` i vy-abi och vy-runtime |
| En påhittad lista från en flikprocess tas inte emot | `spec_m_3_9_a_forged_list_is_refused_as_it_is_read` i vy-ipc |
| Fönstret nekar en lista utan tryck och tystar en röst utan ljud | `spec_m_3_9_*` i vy-shell och vy-audio |
| Högst 64 hörs, och de andra går vidare | `spec_m_3_7_the_64_that_matter_are_heard` i vy-audio |
| Samma svar hörd, ohörd och tystad; listan går vidare | `spec_m_3_7_*` i vy-shell och vy-audio |
| Aldrig över klientens ljudstyrka | `spec_m_3_8_no_list_is_louder_than_the_client` i vy-audio |
| Listor och filer betalas | `spec_9_3_5_lists_and_files_are_paid_for` i vy-runtime |
| Ett block slår upp högst åtta avlägsna platser i filer, röstens egen och slingans början | `spec_11_3_15_a_block_looks_up_few_far_places` i vy-audio |
| Röster som aldrig börjar håller inte utgången öppen | `spec_m_3_5_what_never_begins_is_not_waited_for` i vy-audio |
| Den dyraste listan ryms | `cost_of_a_second` i vy-audio (ett mått, körs för hand) |
