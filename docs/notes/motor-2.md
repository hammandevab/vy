# Motor 2: skugga i vrår, mjuka skuggor, skarpa bilder, relief, solstrålar och bildens färg

Gren `motor2`, ovanpå `konto2`. Ägaren den 12 december: "skulle fortfarande behöva en helt ny
grafikmotor som toppar allt med det dubbla minst". ABI 1.5 gav linjärt ljus, punktljus, glas, glöd
och en filmisk kurva. Det som saknades var det som får en bild att se ut att stå på marken: ljuset
från himlen som når mindre in i hörn, ytor som har höjd, skarpa golv ända bort och en färdig bild.

## Vad som är byggt

ABI 1.6, `SPEC.md` bilaga I, under arbete. Tre importer och tre opkoder, alla i 3D-lagret i linjärt
ljus och alla efter listans `LOOK` och `LIGHT` (hotanalys: `docs/reviews/hotanalys-motor-2.md`).

- **`SHADE`** (`dl_shade`):
  - *Förpasset* (SPEC-I.3.1): klienten ritar listans upplysta `MESH` en gång till, bara djup och
    normal i varje pixels mitt.
  - *Skugga i vrår* (SPEC-I.3.2, I.3.3): 16 punkter i normalens halvklot inom `ao_radius`,
    vridna i ett mönster om 4 × 4 pixlar; varje punkt som ligger bakom något i förpasset, och
    inte för långt bakom, mörkar himlens och markens ljus i pixeln. Jämnat över 4 × 4 pixlar med
    ungefär samma djup.
  - *Mjuka skuggor* (SPEC-I.3.4): solens skugga ur (2k + 1)² texlar med fallande vikt.
  - *Skarpa bilder* (SPEC-I.3.5): en bild i flack vinkel läses upp till 16 gånger längs det håll
    den dras ut (anisotropisk filtrering, men definierad som en regel så att grafikkortet och
    referensen ger samma bild).
  - *Solstrålar* (SPEC-I.3.7): ljus från himlen nära solen, `max(0, v · l)^128`, draget 32 steg mot
    solens punkt i fönstret, och skymt av allt i förpasset.
- **`GRADE`** (`dl_grade`, SPEC-I.3.8): värme, mättnad, kontrast, mörkare hörn och skärpa efter
  tonkurvan.
- **`RELIEF`** (`dl_relief`, SPEC-I.3.6): en bild har sin höjd i alfa. Varje upplyst `MESH` med
  bilden ritas med en normal ur höjdens lutning och ytans riktningar för u och v (ur derivatorna i
  pixelns mitt, som grafikkortet tar ur skillnader mellan grannar). Skuggans förflyttning behåller
  ytans egen normal.

Både referensen (`vy-render/src/scene3d.rs`) och grafikkortet (`gl3d.rs`) ritar allt. På llvmpipe
ligger grafikkortet 0,000 % av pixlarna mer än 16 ifrån referensen i de tre listorna i
`spec_11_3_3_the_gpu_draws_motor_two_within_the_tolerance`.

## Arena

- Alla banor har `SHADE` med skugga i vrår (radie 1 m, full styrka), mjuka skuggor (2), skarpa
  bilder (8) och solstrålar där solen står lågt (0,7 på hamnen i kväll, ruinerna i skymning och
  bruket på hösten, 0,4 annars, ingen på den grå dagen), och `GRADE` med mättnad 1,1, kontrast
  1,08, mörkare hörn 0,22, skärpa 0,35 och värme efter vädret.
- Sexton av bilderna har sin höjd i alfa (`res/make_textures.py`, `HEIGHTS`): kullersten, sand,
  tegel, lådor, containrar, sandsten, puts, tak, trä, plattor, berg, asfalt, betong, gräs och
  husens väggar. Färgen behåller 40 % av ljuset uppifrån vänster den hade inbakat, för ljuset
  från himlen ensamt; resten ger klienten efter var solen och ljusen står. Djupen står i
  `three::RELIEFS`, från 8 mm (sand) till 10 cm (berg).
- Arena kräver ABI 1.6 och ligger på den publika servern före sin release, som före v0.8.0.
- Bilderna med alfa är större: de 21 bilderna är 7,1 MB i stället för 4,4 (SPEC-4.1.5 tillåter 32).

## Mått

- Rasteriseringens budget: `SHADE` kostar en enhet per pixel i fönstret och förpasset en
  sextondel av varje upplyst polygons ruta (SPEC-9.3.3). Arenas dyraste bild i konformansfallen:
  65 % (förut 62 %); bränslet oförändrat, dyraste framen 73 % (`fonsterhopp`).
- Referensen ritar förpasset, skuggan i vrår och strålarna på processorn; i ett fönster ritas ett
  lager med `LOOK` alltid av grafikkortet (SPEC-11.3.4).

## Prövat och ändrat

- Strålarna med `^16`: en stor del av himlen lyste, och strålarna lade en mjölkig dimma över hela
  bilden när ögat såg mot solen. Med `^128` kommer de bara från himlen nära solen (ett `spec:`-commit).
- Skuggan i vrår med radie 0,6 m och styrka 0,8 syntes knappt; 1 m och full styrka gör att lådor och
  väggar står på marken. Den mörkar bara himlens ljus, så den syns mest i skugga.
- Reliefen med djup om några millimeter syntes inte; djupen är fördubblade.
- Skärpan lades till i `GRADE` efter de första bilderna, för att bilden ska bli krispare.

## Efter granskningen (0084)

- Förpassets normal är normerad och skuggan i vrår tas inom `min(ao_radius, z / 4)`: det som är
  nära ögat, som händerna, skuggas i sin egen skala (fynd 2 och 6).
- Arenas bildfärg är mildare (mättnad 1,05, kontrast 1,04, hörnen 0,2, halva värmen), och gräsets
  relief 6 mm (fynd 6).

## Klientens storlek och kodens omfång (SPEC-12.3.1)

- Motor 2 tog Linux-klienten 6 040 byte över taket på 25 MB i CI (64 kB mer än main). PNG-avkodaren
  och dess inflate (`png`, `fdeflate`, `miniz_oxide`) är nu optimerade för storlek: en bild avkodas
  en gång, vid första användningen och utanför framens budget. Det sparade 17 920 byte, mätt lokalt
  före och efter (25 001 944 till 24 984 024). Att också optimera `fontdb`, `flate2`, `serde_json`,
  `gimli` och `object` för storlek gjorde klienten 50 kB större, och `wasmprinter` finns inte i den.
- `vy-shell` med `SPEC.md` och `CLAUDE.md` gick 344 tokens över 400 000. Granskarens GL-fall ligger
  nu i `vy-shell/tests/gl/motor2.rs` och körs av `tests/gl.rs` på dess fönster, i stället för mitt
  eget GL-prov och en egen testfil med en egen händelseloop: 2 058 tokens under taket.

## Öppet

- Klientens mått för bilaga I (SPEC-9.3.3) följer inte arbetet: med `soft` 4, `sharp` 16 och
  relief överallt tar referensen omkring 2,5 gånger så lång tid för samma budget, och skuggan i vrår
  och strålarna mer per enhet än resten (granskning 0084, fynd 3). Arena räknar sina egna
  kostnader efter samma mått, så en ändring av måttet görs tillsammans med Arenas räkning.

- Ägaren har inte sett det i sin klient än: det kräver en klient med 1.6 (provbygget för Windows).
- Bilaga I fryses med den första klient som släpps med den, på ägarens beslut.
