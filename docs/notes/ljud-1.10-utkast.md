# Utkast: ljud i rymden, musik och strömmar (ABI 1.10, bilaga M)

**Ett förslag, inget beslut.** Inget här är byggt, och inget står i `SPEC.md`. Texterna under "Bilaga M" är
skrivna så att de kan flyttas dit som ett `spec:`-commit när valen sist är gjorda. Hotanalysen är
`docs/reviews/hotanalys-ljud-i-rymden.md`. Bilaga F (ABI 1.3) är fryst och ändras inte: `snd_sample`,
`snd_drop` och `snd_play` svarar och låter som förut, också i en 1.10-sida.

## Vad som saknas i dag

- En spelning har inget handtag. En motor kan inte ändra varv, en fiende kan inte höras flytta sig, och inget
  kan sänkas medan någon talar.
- Det finns bara vänster och höger. Framför och bakom låter lika, och ovanför finns inte.
- Musik avkodas i modulen: omkring 125 bränsle per prov, 6 M bränsle för en sekund i 48 kHz och en kanal, av
  480 M. Den räknas av 16 MiB, som rymmer 87 sekunder stereo i 48 kHz. Delarna skarvas en frame hit eller dit.

## Tanken: en ljudlista, som display-listan

Sidan säger inte "starta", "flytta", "stoppa". Den lämnar **hela läget**: var lyssnaren är och vilka röster
som ljuder, var och en med sidans eget nummer. Klienten jämför med förra listan. Ett nytt nummer börjar, ett
som är kvar glider till sina nya värden, ett som är borta tonas ut. Listan gäller tills nästa kommer.

Varför så och inte ett handtag och en import per ändring:

| | En lista | Ett anrop per ändring |
| --- | --- | --- |
| Importer | 1 (och 1 för att öppna ett ljud) | 8–10 |
| 64 röster som rör sig, per frame | 1 anrop, en kopia om 3,9 KB, ett meddelande, ett lås | 64–200 anrop |
| Samma prov för allt som ändras | alltid | kräver en egen "börja" och "klart" |
| Röster som glöms kvar | finns inte: det som inte står i listan ljuder inte | sidan måste släppa varje handtag |
| Inspelning och konformans | listan är hela sanningen för en frame | läget måste räknas fram ur alla anrop |
| En sida som vilar | musiken går vidare utan en enda frame | samma |

## Bilaga M (förslag till text)

### M.1 Version

ABI 1.10 är 1.9 med tilläggen i bilagan. `abi_version()` ger 110 och `abi_minor` 10. Ingen capability tillkommer.

### M.2 Ljud ur paketet

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 81 | `snd_open(id: i32) -> i32` | `(i32) -> i32` | 1.10 |

- `snd_open(id)` gör ett ljud av resursen `id`, rådata i paketet (som SPEC-L.32.1) som är en QOA-fil med en
  eller två kanaler och 8 000–48 000 prover i sekunden. Ljudet får id som SPEC-F.2.2 säger och släpps med
  `snd_drop`. Ingen byte går genom modulen.
- Den prövar i ordning: `E_RESOURCE` när `id` inte är rådata i paketet; `E_ARG` när filen inte är hel QOA
  enligt sin egen början, dvs. när varje frame inte har samma kanaler och takt och filens längd inte är just
  den som dess antal prover ger; `E_QUOTA` när instansen har 256 levande ljud.
- Ljudet räknas inte mot de 16 MiB i SPEC-F.2.2: byten finns redan i paketet och räknas i dess tak.
- Klienten avkodar medan ljudet spelas, eller i förväg. Vilket är klientens eget mått, och svaret röjer inget om det.
- `snd_play` med ett ljud av två kanaler ger `E_ARG`.

### M.3 Ljudlistan

| Nr | Import | Wasm-typ | Från |
| --- | --- | --- | --- |
| 82 | `snd_scene(ptr: i32, count: i32) -> i32` | `(i32, i32) -> i32` | 1.10 |

Vid `ptr` ligger `36 + 60 · count` byte, little-endian. Först lyssnaren: `at`, `forward` och `up`, tre `f32`
var. Sedan rösterna:

| Byte | Fält | Betydelse |
| --- | --- | --- |
| 0 | `key: u32` | sidans eget nummer på rösten, inte 0 och bara en gång i listan |
| 4 | `sound: u32` | ett levande ljuds id |
| 8 | `after: u32`, 12 `at: u32` | 0: börja nu. Annars: börja när rösten `after` når sitt prov `at` |
| 16 | `from: u32`, 20 `until: u32` | första provet, och provet där rösten tar slut (0: ljudets slut) |
| 24 | `loop_from: u32`, 28 `loop_to: u32` | slingan, minst 64 prover (`loop_to` 0: ingen) |
| 32 | `strength: u16` | 0–1 000, som SPEC-F.2.4 |
| 34 | `pitch: u16` | 250–4 000, som SPEC-F.2.4 |
| 36 | `muffle: u16` | 0–1 000: 0 är öppet, 1 000 är bakom en tjock vägg |
| 38 | `priority: u8` | 0–255 |
| 39 | `flags: u8` | bit 0: rösten har en plats; de andra 0 |
| 40 | `x, y, z: f32` | platsen; utan plats är `x` balansen, −1 till 1, och resten 0 |
| 52 | `near: f32`, 56 `far: f32` | full styrka inom `near`, tyst bortom `far` |

- `snd_scene(ptr, count)` ersätter instansens ljudlista. Den prövar i ordning: `E_ARG` när `count` inte är
  0–256, byten inte ligger i modulens minne eller något fält ligger utanför sitt intervall eller inte är
  ändligt; `E_GESTURE` enligt SPEC-F.2.5; `E_QUOTA` vid den nionde listan sedan sidans senaste `vy_frame`
  började. Ett fel ändrar inget.
- En röst är densamma så länge dess `key` står i varje lista. `sound`, `after`, `at`, `from` och slingan läses när
  den börjar. `until`, slingans slut (`loop_to` satt till 0: spela ut), styrka, takt, dämpning, prioritet och
  plats får ändras, och klienten glider till det nya utan klick.
- Allt som ändras i en lista ändras på samma prov. Röster som börjar i samma lista börjar på samma prov och
  går sedan i takt.
- `after` räknas i den andra röstens egna prover, och gäller också när den rösten tystnar eller inte hörs. Så
  byts musik på exakt takt: den nya har `after` = den gamla och `at` = nästa taktstreck, den gamla `until` = samma prov.
- En röst som har tagit slut ligger tyst tills dess `key` har varit borta ur en lista. Klienten säger inte till:
  sidan vet hur långt ljudet är.
- Ett ljud med två kanaler får ingen plats.
- `snd_drop` på ett ljud som en röst spelar tonar ut rösten, som i SPEC-F.2.3. En ny lista som nämner ljudet får `E_ARG`.
- Högst 64 av listans röster hörs samtidigt: de med högst `priority`, och bland lika de starkaste där
  lyssnaren är. De andra går vidare ohörda. Sidan får inte veta vilka. Spelningarna i bilaga F räknas för sig.
- En sida som inte hörs (dold, utan fokus eller tystad) har sin ljudlista kvar, och den går vidare ohörd som
  SPEC-F.2.8 säger. När sidan hörs igen hörs det som då ljuder. När sidan lämnas, laddas om eller stannar är listan borta.
  Klienten får stänga ljudutgången efter en halv minut utan något som hörs (SPEC-11.3.6), också när en lista går
  vidare ohörd: den går då efter klientens klocka.
- Hur en plats blir ljud i öronen är klientens eget mått, som SPEC-F.2.7.

### M.4 Hur det blir ljud (§11.3, inte fryst)

- **Hörlurar eller högtalare** är användarens val i klienten. I hörlurar hörs platsen med örats eget filter
  (HRTF), i högtalare med styrka och tid mellan vänster och höger. Sidan får inte veta vilket.
- **De 16 viktigaste** rösterna med plats får var sitt exakta filter, 128 tappar. Resten läggs i ett gemensamt
  ljudfält (ambisonics, tredje ordningen) som avkodas en gång, hur många de än är.
- **Dämpning** är ett lågpassfilter vars gräns följer `muffle`, och luften tar diskant med avståndet.
- **Avkodningen** ligger i blandaren: en ring om två QOA-frames per röst, inget minne som växer.
- Allt räknas i heltal, som resten av blandaren: samma listor ger samma bitar på varje dator.

## Vad det kostar

Mätt i en prototyp på en molnmaskin, i andel av en kärna. **Inte** mätt i Windows, macOS eller webbläsaren.

| | |
| --- | --- |
| 16 röster i rörelse med exakt HRTF | 10,9 % |
| 64 röster i ljudfältet | 6,7 % |
| Föreslagen blandning, 64 röster | omkring 18 % |
| 64 röster med exakt HRTF (inte föreslaget) | 46 % |
| 64 strömmar QOA i 48 kHz | 2,7 % |
| Sidans egen kostnad för musik | från 6 M bränsle per sekund till noll |

Musik i QOA är 2,3 MB per minut i 48 kHz stereo och 0,58 MB i 24 kHz mono. Paketets tak, 128 MB med 32 MB
per fil, rymmer alltså omkring 14 minuter stereo i en fil.

18 % är mycket på en bärbar dator. Målet för bygget ska vara högst 10 % med 64 röster, och det mäts i `bench`
från första dagen. Når blandaren inte dit sänks antalet exakta filter, inte ljudet i stort.

## Hur det prövas

- `conformance` skriver för varje fall med ljud en facitfil: varje `snd_scene` i klartext per frame, och en
  hash av Vy:s egen blandning. Den första är ABI:t och gäller varje klient. Den andra gäller bara Vy:s klient.
- `vy-cli sound` (byggt i etapp 1) skriver fallet som WAV och mäter det.
- En provsida med ett ljud som går runt huvudet, tre lager musik och ett byte på taktstrecket.

## I vilken ordning det byggs

1. `snd_open` med avkodning i blandaren, och `snd_scene` utan plats: musik, slingor, lager och byten.
2. Plats med vänster–höger och avstånd, prioritet och `muffle`.
3. HRTF och ljudfältet, valet hörlurar eller högtalare, och webbvisningen.
4. `vy_sdk::sound`: en hjälpmodul som håller nummer och glömmer röster som tagit slut.

Varje steg har egna tester och går att granska för sig.

## Val att göra

1. **Får musik fortsätta när användaren kommer tillbaka?** SPEC-F.2.6 säger att det som tystnat aldrig fortsätter.
   Det passar korta ljud, men med en stående lista skulle musiken dö varje gång fönstret tappar fokus, och
   sidan får inte veta om det. Förslaget: listan går vidare ohörd och hörs igen.
2. **Örats filter.** De mätningar som är tänkta (SADIE II) måste ha en licens som tillåter att de skickas med
   klienten. Den är inte läst i filerna än. Utan en sådan räknas filtren fram ur en modell av ett huvud, som är
   sämre på upp och ned.
3. **64 hörda röster** är valt för att räcka och ändå gå att räkna. 32 kostar omkring hälften i ljudfältet.
4. **Linux-klientens tak på 30 MB.** Filtren är omkring 100 KB. Hur mycket som är kvar till taket måste mätas i
   CI:s bygge innan steg 3.
