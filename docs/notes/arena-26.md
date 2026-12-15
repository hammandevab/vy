# Arena 26: flaggan

Ägarens lista 14 december: "Nytt spelläge ska in 1vs1 i typ capture the flag med lite mindre
arenor där flaggan står i mitten och när man dör så hamnar man vid start igen, bästa av 7".

## Vad som byggdes

- Ett fjärde spel, `mode::FLAG`, och en ny bana för det, **Gården** (52 × 34 meter, ljuset nummer 6:
  sommardagen och gräset som sidan redan hade). Rummet tar en plats i varje lag (`State::places`);
  en bot fyller den som är tom, och en människa till får inte plats. Den som byter till flaggan i
  ett eget rum med fler behåller sina människor; bottarna utöver platserna går (`State::trim`).
- Flaggan (`flag.rs`) står mitt på banan när en runda börjar. Rummet tittar på den var 100:e ms:
  den levande som står inom en meter tar den; den som bär den till sin egen start, där den köper,
  vinner rundan; en flagga som ligger går tillbaka till mitten efter femton sekunder.
- Den som slås ut tappar flaggan där den föll och kommer tillbaka vid sin start tre sekunder
  senare (`Figure::back_at`), hel, med de vapen den senast köpt eller började rundan med
  (`Figure::kit`) och sin förmåga som den var. Inget faller av den när den slås ut. Ett lag som
  ingen står i förlorar inte rundan.
- En runda är tre minuter; går tiden ut vinner ingen. Först till fyra rundor vinner matchen, och
  den är som mest sju: efter den sjunde vinner den som leder, och lika är oavgjort.
- Den som kommer in mitt i en runda står vid sin start med en gång. Lämnar den som bär flaggan
  rummet faller flaggan till marken under den.
- Bottarna springer till flaggan, hem med den eller efter den som bär den (eller till bärarens
  start, när de är över femton meter bort), och stannar bara för att slåss med den som står inom
  tolv meter; annars skjuter de medan de springer. Till flaggan går de efter en egen karta över
  rutnätet mot just den punkten (`Nav::toward_point`), eller rakt dit när de ser den.
- Flaggan tas av den som står inom en meter av den längs marken och två meter upp eller ner.
- Trådens version 24: svaret säger var flaggan är, vem som bär den och när spelaren kommer
  tillbaka. En ny händelse, `hap::FLAG`, säger när flaggan togs, föll eller gick tillbaka.
- Sidan: menyn har Flaggan som fjärde spel och öppna rum FLAGG1–9; flaggan ritas på sin stång,
  eller på ryggen av den som bär den; raden i mitten säger vem som har den och när spelaren kommer
  tillbaka; den lilla kartan visar den; ljud när den tas, faller och går tillbaka.

## Banan

Varje start ligger bakom tre tegelskärmar fyra meter höga, en framför och två bakom den med en väg
mellan, så att ingen start ser den andra från någon höjd (samma test som Kanalens och Varvets
gårdar). Längs norr en balkong av sandsten med en trappa upp från öster och en grön container med
en rabatt; längs söder lådor mot muren och en låg mur; kring mitten en låg mur, två tegelpelare och
två rabatter framför flaggans stenyta. Häckar längs muren och en bänk vid starten. Inget går sönder.
Skärmarna, pelarna, containern och lådorna står på hela meter, så att bottarnas rutnät följer
deras sidor (granskning 0103, fynd 4).

## Först till tio

Ägaren 15 december: Utslagning och Zoner är bäst av nitton, först till tio rundor (`WIN`, fem
förut). Flaggan är först till fyra av sju. Ställningen och tabellen säger det spelet har.

## Vad det kostade

- `arena.wasm` är 7,07 MB (taket 7,4) och regelmodulen 870 kB.
- Fyra nya fall (`flaggan`, `flaggbar`, `flaggtagen`, `flaggtillbaka`); menyns bilder och
  semantiska träd ritades om för det fjärde spelet och texten om tio rundor, och tre fall med
  tabellen eller ställningen för samma text.
- Menyns rader för spelen är 21 punkter höga i fliken Spela, så att fyra ryms där tre fick plats
  och listan över rummen behåller sina rader.
