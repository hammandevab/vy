# Sidan: hur koden använder det som är smitt

`vy_smith` svarar med ett **utkast**: en sida med alla filer i. Du ser aldrig filerna själv och ska inte skicka dem; du bygger på utkastet.

```text
vy_smith  recipe: <platsen>                      -> draft A   (en ny sida, med platsen)
vy_smith  recipe: <figuren>, from: A             -> draft B   (figuren också)
vy_build  from: B, files: {}                     -> job C     (sidan som den är: figuren går omkring på platsen)
vy_build  from: C, files: {"src/lib.rs": "…"}    -> job D     (din egen sida)
```

`files: {}` räcker första gången. Begär bilden så här, för platsen byggs lite i varje bildruta och är inte klar tidigare:
`preview: {"size": "960x600", "frames": 120}`. Ett utkast finns kvar i en halvtimme, precis som ett bygge. Smids samma sak om med `from` byts den ut och
sidans kod får ligga kvar.

## Det som ligger i sidan

| Fil | Vad |
| --- | --- |
| `src/lib.rs` | börjarsidan: **alla** smidda figurer går omkring på platsen. Ögat är bakom den första, som går av sig själv tills någon tar tangenterna (W A S D, skift, pilarna eller musen); de andra strövar, och vänder sig och hälsar när den första kommer. **Den är din**: ändra allt |
| `src/forged.rs` | skrivs av smedjan varje gång: `PLACE`, en figur per namn (`KOLERSKA`), och `FIGURES`, alla i den ordning de smiddes. Ändra den inte |
| `res/forged.json` | vad som är smitt, för nästa gång. Rör den inte |
| `manifest.json` | sidans namn, sammanfattning och text är dina att ändra. Lägg egna resurser **sist** i `resources`: numret i koden är platsen i listan |

Läs `src/lib.rs` och `src/forged.rs` med `vy_preview`, `job: <utkastet>`, `read: ["src/lib.rs", "src/forged.rs"]`, innan du ändrar. Skriv om det du behöver
och behåll resten: ordningen i `picture` är den som fungerar.

## Figuren

`forged::KOLERSKA.moves` är `("Ga", sekunder, meter per varv)`. En rörelse som går framåt spelas efter **hur långt** figuren har gått, inte efter klockan,
så glider aldrig foten: `gått / meter % 1.0 * sekunder`. En som står (0 meter) spelas efter klockan.

```rust
let pose = figure.clip("Halsa", t, None)?;                 // ställningen vid t sekunder
figure.go(pose, 1.0 - exp(-10.0 * dt), place([x, y, z], yaw));   // dit, mjukt; yaw 0 ser åt z, norrut
```

En **figur till** behöver ingen kod: smid den in i utkastet, så är den med (`for made in forged::FIGURES`). Vad den gör av sig själv står i `Walks::beside`; det
är där du skriver att smeden står kvar vid sin eld. Det den håller i är en egen form som följer handen: `held.meshes_at(f, &grip(&who.figure))`.

Ska den första gå en egen väg, byt `first.by_itself(place)` i `steps` mot riktningen till nästa punkt på en lista. Punkterna är de du skrev under `[stig]`.

## Platsen

| Anrop | Vad |
| --- | --- |
| `Place::new(forged::PLACE.unwrap())` | i `init` |
| `place.builds()?` | en gång i varje bildruta tills den svarar `true`; `share()` är hur mycket som är klart, för ridån |
| `place.height([x, z])` | markens höjd |
| `place.ground().start()`, `.yaw()` | var och åt vilket håll man börjar |
| `place.ground().keeps(p)` | `p`, eller kanten av det man får gå på |
| `place.ground()` till `Walker::step` | träd, stenar, klippor och djupt vatten går det inte att gå igenom |
| `place.frames(dt, (ögat, bröstet), bränsle)` | i varje bildruta: hur mycket figurerna kostar, så att platsen ritar enklare när det behövs |

Allt på platsen är i meter, x åt öster och z åt norr, samma tal som i receptet: det du skrev på `[4.5, 9]` finns där.

**Ordningen i bilden** är listans egen och måste hållas: `scene`, allt fast (`place.meshes`, dina egna `mesh`), `look`, `shade`, `grade`, **alla** `relief`,
`place.matters(f, now, &dina)` (den tar emot figurernas `Matter`), figurernas `bends`, `place.many`, och `place.waters` sist. Text och knappar ritas efter.

**Eget med raka kanter**, en brevlåda eller en bänk, gör du med `vy_sdk::shapes` (`cuboid`, `lathe`, `ball`), en gång, i `loads`:

```rust
let mut m = Model::new();
vy_sdk::shapes::cuboid(&mut m, [-0.17, 1.0, -0.24], [0.17, 1.3, 0.24], [150, 34, 24], 1.0);   // två hörn i meter, en färg
self.letters = Some(m3::upload(&m.to_bytes())?);
```

och ritar det efter `place.meshes`: `f.mesh(letters, &Mesh::new(place([x, place_of.height([x, z]), z], yaw)))?`, där `place(…)` är `vy_sdk::space::place`. Det som
ska stå stadigt når en halvmeter ned i marken. Färgerna är vanliga, 0 till 255, och ser klarare ut i solen än man tror. Man går igenom det: vill du inte det,
knuffa undan `body.at` själv.

## Om något inte stämmer

| Du ser | Gör så här |
| --- | --- |
| bara titeln och ett streck i bilden | platsen är inte klar: `frames: 120`, eller upp till 240 |
| `warning: … used more than the 8 ms budget` | en trädsort mindre, färre trianglar (`[bild]`), eller en figur mindre; se handbokens del 12 |
| filerna är över 8 MB | `storlek = 512` under figurens `[bild]`, färre `klipp`, färre trädsorter |
| `no such job` | en halvtimme har gått: smid samma recept igen, det går fort, och bygg med din text av `src/lib.rs` |
