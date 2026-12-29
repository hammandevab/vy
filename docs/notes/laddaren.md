# Laddaren: vad en kropp kostar att hämta in, och varför ingen väger för hand

Mätt den 28 december 2026 med `vy-cli conformance --frames` och en provsida som läser tolv av exempelsidornas kroppar
(5,7 MB `.vyt`), byggd som en sida ges ut (`opt-level = "s"`, `lto`). Bränslet är detsamma på varje maskin.

| Steg | Bränsle per byte | Vad det beror på |
| --- | --- | --- |
| läsa en fil (`File::read_next`) | 1,00 | klientens pris (SPEC-L.32.3) |
| läsa igenom ett föremål utan skelett (`Asset::parse`) | 0,01–0,04 | bara huvudena |
| läsa igenom en figur med skelett och klipp | 1,3–3,9 | varje hörns leder och varje tal i klippen prövas |
| lämna en del utan skelett till klienten | 4,01 | klientens pris (SPEC-9.3.4) |
| lämna en del med skelett | 5,3 | klientens 4, och hörnen sätts ihop med sina leder |

Före ändringen kostade figurerna 3,0–5,8 och 7,0: varje tal lästes med två gränser att pröva, och en kopia på 36 byte är ett
anrop i en sida som byggs liten.

**Därför behöver en kropp ingen vikt.** `vy_sdk::store` räknar ut steget ur antalet byte och om filen har skelett eller klipp,
med lite marginal. Provsidan laddar allt på åtta frames, och den tyngsta kostar 5,9 av 8 miljoner. Varje frame kostade 63 till
98 % av vad förrådet hade räknat med, aldrig mer.

**Det sidan bygger själv** går inte att räkna ut så. Där väger `vy-cli weigh` varje arbete ur en körning, och vikten hittas på
arbetets namn. En ny fil flyttar alltså ingen annans vikt, och det som ingen har vägt får en egen frame.

**Känt.**

- En annan version av klienten kan ha ett annat pris. Säger den till (`Event::Budget`) tar `too_much` en fjärdedel mindre i
  varje frame därefter.
- Förrådet behåller varje fil det har läst i sidans minne, så att en plats man kommer tillbaka till bara lämnas till klienten
  igen. En sida med mer än omkring 200 MB kroppar ryms därför inte i de 256 MB en sida kan ha.
- Bilderna räknas inte: klienten packar upp dem när de ritas första gången, och det är inte sidans bränsle.
