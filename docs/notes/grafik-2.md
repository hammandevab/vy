# Grafik 2 – vapen, flammor och det skotten lämnar

Grenen `grafik2`. Andra steget av ägarens beställning "hotta upp grafiken 2 snäpp till på alla
plan" och "nu kör vi på med riktigt snygg grafik". Det första steget, världen och ljuset, är
`docs/notes/grafik-1.md`. Inget i ABI:t eller klienten är ändrat: allt är sidan (`modules/arena`)
och ett exempel i dess regler.

## Vad som är ändrat

- **Vapnen har slipade kanter** (`models::bevelled`). Varje låda i ett vapen ritas med sidorna lite
  indragna och en remsa längs varje kant, vars hörn har de två sidornas egna normaler. Ljuset går
  då över kanten från den ena sidan till den andra, och kanten tar ljuset som en filad kant gör.
  En liten triangel sluter varje hörn. Lådan har lika många hörn som förut (24), bara fler
  trianglar (44 i stället för 12), eftersom klienten tar betalt för varje byte som laddas upp.
  Fasen är högst 4 mm och högst 30 % av lådans halva tjocklek. Samma lådor används nu för
  alla lådor i figurerna (kängor, bälte, handskar, fingrar, hölster) och i granaterna
  (`models::block`). Den gamla lådan gjorde sidorna mörkare nedtill när den nådde under sin egen
  nollpunkt; det gör den nya inte, och bilden ligger vriden ett kvarts varv på några sidor.
- **Mynningsflamman** (`models::flash`) är en stjärna tvärs över mynningen, som syns bakifrån som
  en blixt, och fyra tungor i kors framåt, som syns från sidan. Den är vitglödande där den börjar
  och orange i spetsarna. Varje skott vrider och skalar den på sitt eget sätt (`models::flash_turn`),
  så att två skott aldrig ser lika ut. Vapnet i handen lyses upp varmt så länge flamman brinner.
- **Tomhylsor.** Spelarens egna tre senaste skott kastar var sin mässingshylsa åt höger och uppåt
  ur vapnet; den snurrar och faller bort på en knapp halv sekund (`Client::cases`).
- **Där skotten tar.** Ett skott som träffar en vägg, en låda eller marken lämnar ett hål som
  ligger på ytan, vänt dit ytan vetter och vridet slumpvis (`models::hole`, `client::surface`):
  svart i mitten, mörkt omkring och en trasig ring av bruten yta, tonad efter vad ytan är av
  (tegel rött, trä ljust, metall blankt). Vid en kant flyttas hålet in så att inget av det hänger
  ut (`client::on_face`), och i marken ligger det över skuggan vid foten och färgen. Den första
  halva sekunden kommer tre dammpuffar ut ur hålet och faller ihop, och sex flisor flyger ut och
  faller. Mot metall slår skottet gnistor: sju korta ljusstreck som flyger ut och faller, och
  mindre damm. Ett skott som slutar i luften och ett knivhugg lämnar ingenting. Blod ritas som
  förut.
- Sidan vet vilken yta ett märke ligger på genom att söka den närmaste sidan av det som står inom
  två centimeter från punkten (reglernas register över banans lådor), eller marken.

## Vad det kostar

- Bränsle: den dyraste bilden i konformansfallen är 70 % av en bild (`arena-1280x800@1-mvp`),
  förut 68 %.
- Att rita: högst 75 % (`-rokfyra`), som förut. Hål, damm, flisor och gnistor ritas inom samma
  del av bilden som märkena och skottens spår (`Shares::sparks`), det nyaste märket först. Hålet
  räknas som klienten räknar det (`Shape::charge`, som röken), dammet som bollar (`whole`),
  flisorna som kuber och gnistorna som spår (`bar_cost`). Flamman och hylsorna har ingen del:
  hylsorna kostar under en tiondel av ett fönster, och en figur som skjuter rakt mot ögat på
  nära håll upp till 3,5 fönster av 64.
- En ny delad modell (hålet): den första banan är klar efter 47 bilder av 50.
- Sidan (modulen): 449 860 byte, 12 KB mer.

## Att se hålen

I konformansfallen syns inga hål: sidan läser inte de händelser som redan finns i rummets första
svar (`Client::happenings`), och fallen svarar likadant varje gång. För att se dem byggdes en kopia
av sidan där första svarets händelser läses, och reglernas exempel `moment` fick två val:
`shot:<x>,<y>,<z>` (ett skott från en bot i det andra laget har just slutat där, i decimeter) och
`holes:<n>` (så många skott har just slutat där spelaren tittar). Kopian är inte incheckad.

## Tester

`a_worked_box_has_a_plain_box_s_corners_and_soft_edges`, `every_flash_is_turned_its_own_way`,
`a_mark_lies_on_the_face_it_took`, `a_hole_is_flat_and_dark_in_its_middle` och
`every_shot_throws_out_its_case`. Alla Arenas guldbilder är ritade om (vapnen och händerna syns i
de flesta).

## Efter granskningen

Granskningen (`docs/reviews/0060-grafik-2.md`) fann fyra saker som borde rättas och tre som kunde
vänta. Alla sju är tagna om hand, och granskarens tester är gröna, också i grindens bygge utan
`--release`.

- **Fynd 1, grinden.** Hylsornas tider började på det minsta tal som finns, och sidans klocka
  minus det rymdes inte i talet: i grindens bygge kraschade 20 av sidans tester. De börjar nu på
  hälften av det, och åldern räknas så att den aldrig kan svämma över.
- **Fynd 2, nya skott som inte syntes.** Märkena gås igenom det nyaste först, och hålet räknas
  som klienten räknar det i stället för omkring 40 gånger för dyrt (`small_cost` och testet för
  den är borta). Dammet är också mindre.
- **Fynd 3, hål i luften.** Ett skott som slutar där sidan inte hittar någon yta, och ett
  knivhugg, får märket `NOWHERE`, och för det ritas ingenting.
- **Fynd 4, hål under skuggan och färgen.** Ett hål i marken ligger 2,3 cm upp, över skuggan vid
  foten (1,5 cm) och färgen (2 cm).
- **Fynd 5, hål som hängde ut vid en kant.** Hålet flyttas in från ytans kanter, och på en yta som
  är smalare än hålet blir det smalare (`client::on_face`).
- **Fynd 6, dammet.** Mindre puffar, och mörkare på marken, där de var nästan vita mot asfalten.
- **Fynd 7, lådorna.** Noteringen säger nu att alla lådor i figurerna fick de nya kanterna, och
  vad som försvann med de gamla.
