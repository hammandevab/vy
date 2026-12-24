# Ljud i rymden, musik och strömmar: varför det är byggt som det är (ABI 1.10)

Reglerna står i `SPEC.md`, bilaga M och SPEC-11.3.15. Det här är skälen och måtten.

## En ljudlista, som display-listan

Sidan säger inte "starta", "flytta", "stoppa". Den lämnar hela läget: var lyssnaren är och vilka röster som
ljuder, var och en med sidans eget nummer. Klienten jämför med förra listan. Ett nytt nummer börjar, ett som är
kvar glider till sina nya värden, ett som är borta tonas ut.

| | En lista | Ett anrop per ändring |
| --- | --- | --- |
| Importer | 1 (och 1 för att öppna ett ljud) | 8–10 |
| 64 röster som rör sig, per frame | 1 anrop, en kopia om 4,1 KB, ett meddelande, ett lås | 64–200 anrop |
| Samma prov för allt som ändras | alltid | kräver en egen "börja" och "klart" |
| Röster som glöms kvar | finns inte | sidan måste släppa varje handtag |
| Inspelning och konformans | listan är hela sanningen för en frame | läget måste räknas fram ur alla anrop |
| En sida som vilar | musiken går vidare utan en enda frame | samma |

Bussar, sänkning under tal, musiklager och taktbyten är inget klienten behöver veta om: de är styrkor och
`after`/`at` i listan, och ligger i `vy_sdk::sound`. Ett enda eko ligger i klienten, för det går inte att göra av listor.

## Örat

Varje röst får sexton vikter (klotytfunktioner av tredje ordningen) och en fördröjning per öra, och läggs i
sexton summor som sedan filtreras en gång. Filtren är alltså desamma för alla röster, och röst 64 låter lika bra
som röst 1. Utkastet hade exakta filter för sexton röster och ett grövre ljudfält för resten; det här är
billigare och har ingen gräns där ljudet blir sämre.

Fördröjningen mellan öronen ligger utanför filtren, och filtren är minfas. Därför räcker 32 tappar: anpassningens
fel mot mätningen är detsamma med 32 som med 96 (1,1 dB under 1,5 kHz, 1,7 dB till 4 kHz, 3,1 dB till 8 kHz).
Fjärde ordningen gav 0,2–0,4 dB mindre fel för hälften mer arbete.

Mätningen är SADIE II, konsthuvudet D1 (University of York, Apache 2.0). `tools/ljud/ora.py` gör tabellen, 1 KB.
Ett mått huvud är inte användarens: vänster, höger och avstånd hörs säkert, framför och bakom oftast, upp och
ned sämst. Så är det för alla spel utan egen mätning av spelaren.

## När det blir för starkt

Förut vreds hela summan ned. Sex fulla smällar tog musiken med sig 18 dB, i en tiondels sekund. Nu får ingen röst
vara starkare än ett tak som sänks tills summan ryms, så det är smällarna som delar på platsen. Begränsaren finns kvar
och håller summan prov för prov tills taket har kommit ned.

| | Förut | Nu |
| --- | --- | --- |
| Musik 10–50 ms efter sex fulla smällar | −17 till −18,5 dB | −1,7 till −3,8 dB |
| Ljus ton under fyra fulla basljud | −11,0 dB | −0,1 dB |
| Smällen själv, 5–10 ms in | 8 019 | 11 959 |

Musiken är en ton på 500 Hz, den ljusa tonen är på 3 000 Hz, och smällen är 0,2 s. Ett klick på 2 ms är slut innan
taket ser efter, och räknas ändå: annars vore det musiken som såg starkast ut (granskning 0153). Ekot av det som var
starkt lyder taket som en röst till. Det som tonas ut när fliken byts går ut så starkt som det hördes, vid sidan av
den nya flikens volym.

Taket ser inget i förväg: då skulle varje ljud komma 5 ms senare. Därför hörs en kort nedvridning i smällens första
10 ms, där örat ändå är upptaget. Ljud som är lika starka ger vika lika mycket; vad som är viktigast säger sidan, med
`Desk::duck`.

## Vad det kostar

`cargo test --release -p vy-audio -- --ignored --nocapture cost`, i andel av en kärna på en molnmaskin (x86-64,
SSE2). Inte mätt på Windows eller macOS.

| 64 röster | Andel |
| --- | --- |
| i rörelse, hörlurar, 48 kHz | 4,0 % |
| i rörelse, högtalare | 1,4 % |
| i rörelse, QOA, eko och väggar | 7,6 % |
| stereoströmmar ur QOA | 5,3 % |
| 64 nya röster varje block, var och en med en ny slinga | 27 % |
| det värsta en sida kan be om, av det som mätts | 28 % |

Målet var högst 10 % för 64 röster. Sidans egen kostnad för musik går från 6 M bränsle per sekund till noll.
Musik i QOA är 2,3 MB per minut i 48 kHz stereo. En fil är högst 32 MB: omkring 14 minuter.

## Vad som inte är byggt, och varför

- **Surround (5.1, 7.1, objekt).** Blandningen är två kanaler. Med hörlurar ger fler kanaler ingenting, och med
  en hemmabioanläggning måste varje utgång (WASAPI, AudioToolbox, ALSA) förhandla om kanaler och gå att pröva mot
  riktig utrustning, som inte finns i CI. Listan säger var ljuden *är* och inte vilken högtalare, så klienten kan
  få det senare utan ny ABI och utan att en sida ändras.
- **Ett tätare format än QOA.** Opus eller Vorbis ger ungefär en femtedel så stora filer, men avkodaren är tiotusentals
  rader som tolkar främmande byte i processen som har fönstret. QOA är 60 rader som inte kan misslyckas.
  Paketets tak rymmer nära en timme stereomusik i QOA. Ett format till är en ny import eller en ny filtyp i
  `snd_open`, i en senare version.
- **Simulerad akustik i klienten.** Klienten känner inte sidans värld: 3D-lagret ritar modeller, och säger inte vad
  som är vägg. Sidan vet det, och har redan strålar mot sin egen värld. `vy_sdk::sound` räknar `muffle` och eko ur sådana.
