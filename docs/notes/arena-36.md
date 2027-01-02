# Arena 36: Skärgården i egen dräkt

Ägarens tredje flaggskepp på sajten ska vara Arena, när det ser ut som Kullen och Gläntan. Skärgården är den första banan i den nya dräkten.
Spelet är detsamma: reglerna (`modules/arena/rules`) och rummet är orörda, och de andra nio banornas bilder är lika till sista punkten.

## Vad som byggdes

- **Banan kommer ur ett recept.** `tools/banfacit` skriver ut reglernas klossar som JSON, och `recept/skargarden.toml` i smedjan gör mark, hällar, snår,
  vatten, hus, himmel och ljus som står på dem. Inget mått är skrivet av för hand.
- **Sidan** ritar den med `vy_place::Place` genom `src/skar.rs`. Banan är ett enda jobb i `three.rs` (`Job::Floor`), och `Three::draw` hoppar över de
  andra banornas himmel, golv, väggar och rekvisita där. Rök, bländning, skott, figurer och vapen är som förut.
- **Ljuset** är platsens eget: solen i väster, 36 grader upp, så att den når ned i hälften av gångarna. Skuggorna är ljusa nog att en figur i dem syns.
- **Det som ligger i vattnet flyter.** Reglernas golv är havets botten, åtta centimeter ned. Tappade vapen, minor och granater ritas på ytan.
- **Fönstren** i stugan och båthuset har ljust glas inifrån men ingen sikt: i reglerna är väggen tät bakom rutan. På en vanlig plats är rutorna klara
  och man ser ut och in (`glas` i receptet).
- **Måsar och dyning** hörs svagt (`skar::Airs`, `res/make_skar_sounds.py`), under ett steg på tio meters håll.

## Att det skymmer rätt

`skar_tests::what_is_drawn_hides_whom_the_rules_hide` drar 120 000 blickar mellan platser där någon kan stå, hälften i ett hopp, och jämför
`shot::clear` med trianglarna som ritas. De ska säga samma sak, utom där en ände flyttad högst tolv centimeter ändrar reglernas svar.
`what_grows_hides_nobody` gör detsamma för snårens skott och träden, och `what_grows_on_the_ground_is_low` håller växterna under 35 centimeter.
Proven hittade sex sorters fel på vägen: snårens rundade hörn, gluggar i rösena, en bro av berg som stack ut, stugans takfot, bodens takås och
springan mellan två klossar som bara möts i ett hörn.

## Bara det som kan synas

Snåren är sex meter höga. `skar/syn.bin` säger för varje ruta om två meter vilka av banans 480 delar som syns därifrån eller kastar en skugga som
syns (`smide/syn.py`, räknat snällt: det som skymmer räknas 35 centimeter smalare än det är). Ungefär två av fem listas.

## Vad det kostar

| | Före | Nu |
| --- | --- | --- |
| En spelare, jämn gång | 2,1–2,5 miljoner | 2,7–3,8 |
| Tio figurer inom elva meter, skott och hål | inte mätt | 5,2–5,8 |
| Dyraste bilden medan banan byggs | 5,2 | 5,2 |
| Dyraste bilden när vapnen byggs med tio i bild | inte mätt | 7,8 |
| Bilder innan banan syns (`shared` och banan) | omkring 60 | omkring 110 |
| Modul och filer, med banan | 7,36 + 10,06 MB | 7,42 + 9,69 MB |
| Modul och filer, också med de nya händerna och vapnen | | 7,45 + 12,93 MB |

Figurerna kostar 3,3 miljoner av det: så många syns aldrig i Flaggan, som är en mot en, men nästa bana i samma dräkt kan ha dem.

- De andra banornas bilder är packade om till förlustfri WebP, med samma punkter: 10,06 MB blev 4,18. Skärgårdens fyra gamla bilder är borta.
- På banan byggs inget av de andra banornas modeller, ljuden avkodas en bit i taget i stället för två, och ljud och det som är dyrt att bygga väntar medan flera figurer syns
  (`dressed` i `Page::frame`). Annars föll de i samma bild som banan, som då gick över taket.
- Träd har en tredje form här, hela trädet som en modell om några hundra trianglar, från 9 till 24 meters håll.

## Vad som krävs

Sidan är höjd från ABI 1.6 till 1.10 och får 512 sidor minne i stället för 192. En klient äldre än v0.9.0 visar reservtexten.

## Hur den görs om

`python3 smide/ny_plats.py recept/skargarden.toml …` i smedjan skriver filerna till `modules/arena/res/skar/` och Kullens; `tools/arena_cases.py` har deras
ordning. Ändras banan i `maps.rs`: kör `cargo run --manifest-path tools/banfacit/Cargo.toml -- Skärgården`, lägg filen bredvid receptet, och kör
`skar_tests`.

## Vad som inte är prövat

Ett riktigt grafikkort, en webbläsare, en telefon, två spelare i samma rum, och hur måsarna låter: ljuden är räknade och inte lyssnade på.

## Berg i stället för snår

Snåren stod som häckar. Nu är 46 av de 72 klossarna berg och häll: alla som är minst två meter breda och femton kvadratmeter stora
(`facit.Hallberg` i smedjan). De görs som Fjällets berg (`fjall.bergvaggar`) men slipade av isen: blocken går mjukt över i varandra, krönet är rundat, och
vid havet går det svarta bandet över dem som över hällarna. Väggen viker in högst knappt halva klossens bredd, så att den aldrig når igenom. De små
klossarna är gröna som förut. Banan är fortfarande lika åt båda hållen.

Skotten på det som är grönt mäts från reglernas klossar och når högst 17 centimeter ut. Väggen är rund i hörnen och vetter snett där, så det räckte inte att
mäta från väggen: två skott hade dolt någon som reglerna visar.
