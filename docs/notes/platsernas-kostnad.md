# Vad en plats kostar per bild

Ägaren sa att Vinterbyn laggar i Edge. Ritaren var redan fyra gånger snabbare; det som återstod var sidans egen räkning. Den här grenen räknar mindre
utan att ta bort något ur bild. Allt ligger i `vy_place`, `vy_sdk::sight` och `vy_rules::place`, så Vinterbyn, Gläntan, Kullen och Arenas två banor i egen
dräkt delar det.

## Mätt

Samma gång i alla tre, 1280 × 800, 1 100 bilder med `vy-cli conformance --frames`. Miljoner bränsle per bild.

| | Medel före | Medel nu | Högst före | Högst nu |
| --- | --- | --- | --- | --- |
| Vinterbyn | 4,75 | 2,78 | 6,15 | 3,68 |
| Gläntan | 4,68 | 3,70 | 5,48 | 4,98 |
| Kullen | 4,20 | 3,89 | 5,70 | 5,62 |

I Vinterbyn har sidans egen del gått från 2,3 till 1,0 i medel. Resten tar klienten för trianglarna och listan (`FUEL_PER_TRIANGLE`,
`FUEL_PER_DRAW_BYTE`), och den blir bara mindre när färre saker eller trianglar listas.

## Vad som gjordes

- **Stolparna ligger i rutor** (`Ground::about`). Ögat frågar omkring femtio gånger per bild om det är fritt, och gick förr igenom alla 434 stolpar varje gång.
- **En snöflingas fasta tal räknas en gång** (`Flake`), och de flesta flingor faller bort innan svängningen räknas. Rök, glitter och flingor prövas inte mot
  isen, för den speglar dem ändå inte.
- **Lådor i stället för bollar** (`Sight::sees_block`). Ett träd är tolv meter högt och fem brett; bollen runt det var sexton åt alla håll.
- **En skugga följs till platsens lägsta mark** och inte längre, och prövas exakt längs hela vägen (`Sight::sees_block_shadow`).
- **Det som står prövas i rutor om nio meter**, och träd av samma sort och form ritas med ett enda anrop (`Grove`).
- **Träden har en form till** (`Fine::Mid`): alla kvistar, men platta, och grenar utan de böjar som ändå inte syns. Den tar vid fem till åtta meter bort och har
  knappt hälften så många trianglar. Längre bort än fyrtio meter ritas varannan kvist, större, och toppen som den är (`Grown::sparer`).
- **Två plantor av samma sort ritas som en** när de står lagom långt isär (`two` i `meadow.rs`). Den andra flyttas högst 25 centimeter.

## Prövat och förkastat

- En tredjedel av kvistarna på måfå långt bort: granarnas toppar blev glesa mot himlen.
- En enklare form för träd som bara syns som skugga: skuggan hoppade när trädet kom in i bild.

## Vad som är kvar

I Gläntan och Kullen går det mesta till ängen och träden. En planta i listan kostar klienten 480 hur liten den än är, och två av tre ritas redan i par.
Mindre än så blir det bara med färre plantor, och då glesnar ängen.
