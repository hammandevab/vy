# Arena 36: Skärgården i egen dräkt

Ägarens tredje flaggskepp på sajten ska vara Arena, när det ser ut som Kullen och Gläntan. Skärgården är den första banan i den nya dräkten.
Spelet är detsamma: reglerna (`modules/arena/rules`) och rummet är orörda, och de andra nio banornas bilder är lika till sista punkten.

## Vad som byggdes

- **Banan kommer ur ett recept.** `tools/banfacit` skriver ut reglernas klossar som JSON, och `recept/skargarden.toml` i vy2 gör mark, hällar, snår,
  vatten, hus, himmel och ljus som står på dem. Inget mått är skrivet av för hand.
- **Sidan** ritar den med `vy_place::Place` genom `src/skar.rs`. Banan är ett enda jobb i `three.rs` (`Job::Floor`), och `Three::draw` hoppar över de
  andra banornas himmel, golv, väggar och rekvisita där. Rök, bländning, skott, figurer och vapen är som förut.
- **Ljuset** är platsens eget: solen i väster, 36 grader upp, så att den når ned i hälften av gångarna. Skuggorna är ljusa nog att en figur i dem syns.
- **Det som ligger i vattnet flyter.** Reglernas golv är havets botten, åtta centimeter ned. Tappade vapen, minor och granater ritas på ytan.
- **Måsar och dyning** hörs svagt (`skar::Airs`, `res/make_skar_sounds.py`), under ett steg på tio meters håll.

## Att det skymmer rätt

`skar_tests::what_is_drawn_hides_whom_the_rules_hide` drar 120 000 blickar mellan platser där någon kan stå, hälften i ett hopp, och jämför
`shot::clear` med trianglarna som ritas. De ska säga samma sak, utom där en ände flyttad högst tolv centimeter ändrar reglernas svar.
`what_grows_hides_nobody` gör detsamma för snårens skott och träden, och `what_grows_on_the_ground_is_low` håller växterna under 35 centimeter.
Proven hittade sex sorters fel på vägen: snårens rundade hörn, gluggar i rösena, en bro av berg som stack ut, stugans takfot, bodens takås och
springan mellan två klossar som bara möts i ett hörn.

## Bara det som kan synas

Snåren är sex meter höga. `skar/syn.bin` säger för varje ruta om två meter vilka av banans 474 delar som syns därifrån eller kastar en skugga som
syns (`smide/syn.py`, räknat snällt: det som skymmer räknas 35 centimeter smalare än det är). Ungefär två av fem listas.

