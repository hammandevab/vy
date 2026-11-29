# Bildtid i fönstret: var en bilds tid går på en riktig dator

Gren `bildtid`. Skrivet av byggagenten.

## Varför

Ägaren fotograferade Hopp på sin dator: nivå 5, `51 bilder/s · 19,5 ms · budget ≈ 60 %`. Sidan
höll sig alltså långt inom frame-budgeten (SPEC-5.3.3), som är logisk tid och densamma på varje
dator, och fick ändå inte sina 62,5 bilder i sekunden. Det som inte hann var klientens egen
ritning i fönstret, och klienten hade inget sätt att säga var tiden gick. SPEC §13 är väggtid på
en riktig maskin, och M3:s grind väntar på att den mäts på ägarens dator; här finns bara en
grafikdrivrutin i mjukvara.

## Vad som är byggt

Fönstret tar tid på varje bild det visar och lämnar den till skalet (`Shell::presented`).
`crates/vy-shell/src/pace.rs` behåller de 120 senaste och gör rader av dem. Raderna står i
devtools (F12), i fliken "Display list", mellan räkningen av opkoder och listan:

```
Bildtid i fönstret, 120 bilder:
  mellan bilder: medel 19,5 ms (51 bilder/s), P50 16,7, P95 33,4
  rita: P50 14,9 ms, P95 17,6
  visa: P50 1,3 ms, P95 1,3
  sidan, 2560 × 1340 px: grafikkortet ritade 118 bilder, processorn 2
  rita sidan: P50 12,3 ms, P95 12,6, varav bygga instanser och banor 9,3
  till grafikkortet: 5401 kB per bild, 1603 instanser
  fönstret: 2560 × 1440 px, skala 1,00
  väg: presentation: OpenGL; raster: OpenGL 4.6 (…)
```

(Talen ovan är påhittade för att visa formen; inga är mätta.)

- **mellan bilder** är tiden från att en bild visats till att nästa visats. Medeltalet är det
  en sida ser som bildtakt. En vila längre än en kvarts sekund räknas inte, och efter den börjar
  mätningen om.
- **rita** är huvudprocessens arbete för bilden fram till sista GL-anropet: fönstrets ram och,
  när sidan ändrats, sidan. På processorvägen ritar skalet sidan i sin egen ram, och den tiden
  ligger här.
- **visa** är buffertbytet. Väntar drivrutinen på skärmen är det väntan och inte arbete.
- **sidan** säger vem som ritade den: grafikkortet, eller processorn för en bild som
  GL-vägen inte ritar (då laddas hela bilden upp).
- **rita sidan** är hela anropet: textkörningarna, det som byggs åt grafikkortet och GL-anropen.
  "Bygga" är den del där banornas täckning rasteriseras, och det görs på processorn: en `PATH`
  ritas inte av grafikkortet i den här klienten.
- **fönstret** och **väg** säger hur stort fönstret är i fysiska pixlar och vilken väg som ritar.

Det som inte står på någon rad är sidans egen tid i sin flikprocess och väntan på nästa takt:
det är "mellan bilder" minus "rita" och "visa".

Raderna görs om en gång på 60 bilder, och panelen ritas om bara då och bara när fliken visas.
Att titta på talen lägger alltså en omritning av panelen i sekunden till dem, inte en per bild.

## Vad som redan är känt om Hopp på en bred skärm

I v0.3.0 ritas en bild med en bana bredare än 2 048 fysiska pixlar helt på processorn
(`docs/notes/hopp-grafik.md`, "Fynd i klienten"). Det är rättat på `main` sedan granskning 0021
men finns inte i någon release. Om ägarens fönster är bredare än så förklarar det 51 bilder i
sekunden; raden "sidan" säger det direkt: "processorn ritade".

Också på `main` rasteriseras banor på processorn och laddas upp som en textur varje bild. För
Hopp och Dockor, som bara är banor, gör grafikkortet alltså lite. Hur lång tid det tar på en
riktig dator säger raden "rita sidan".

## Tester

- `pace.rs`: raderna ur kända tider, att mätaren glömmer gamla bilder och vilor, avrundningen.
- `devtools_show_what_the_windows_frames_took` (skalet): raderna står i "Display list", panelen
  ritas om när de ändras och bara då, och en annan flik visar dem inte.
- `spec_11_4_1_display_list_pane`: raderna står mellan räkningen och opkoderna.
- `tests/gl.rs`: varje gång fönstret komponeras med GL prövas vad kompositionen säger om sidan
  (duken, vad som gick till grafikkortet, vem som ritade), och att en sida ritas en gång per
  lista.

## Inte gjort, inte prövat

- Fönstrets egen tidtagning (`App::present` i `window.rs`) har inget test: den behöver ett
  fönster. Den är fyra tidpunkter och en subtraktion.
- Inget är kört i ett riktigt fönster eller på ett grafikkort. Raderna har jag sett i tester,
  inte på en skärm.
- Windows och macOS är byggda av CI, inte körda. På macOS finns ingen GL-väg, och raderna om
  sidan och grafikkortet saknas där.
- Med devtools öppet är sidans yta 440 pixlar smalare. Talen gäller den ytan.
- Sidans tid i flikprocessen mäts inte för sig.
