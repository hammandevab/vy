# Multiplayer – förslag: rum och en motor utan tick

**Status:** förslag under bygge. Sidan är inte normativ och ingenting i ABI:t ändras: ABI 1.0 och
1.1 är frysta och rörs inte, och klienten v0.4.0 räcker för att spela. Rummen är ett koncept i
servern, som `tools/koncept3d` var för 3D-lagret; vad som ska bli normativ text avgör ägaren när han
har spelat (sist på sidan).

Ägaren bad den 5 december 2026 om multiplayer först: all beräkning på servern, en motor utan tick,
och ett arenaspel i 3D för 2–10 spelare på en server med flera rundor per match.

## Läget i dag

- En sidas modul körs hos spelaren, i flikens sandbox. Servern (`vy-serve`) lämnar ut signerade
  paket och räknar ingenting. Multiplayer är första gången något i Vy räknas på en server.
- En sida når nätet bara genom `fetch_begin` (SPEC-5.2.7): en fråga och ett svar, och hela svaret
  buffras innan sidan får det. Det finns ingen kanal där servern skickar själv.
- Klienten v0.4.0 gör en fliks anrop ett i taget, i den ordning sidan ställde dem
  (`crates/vy-shell/src/page.rs`, `spawn_request_worker`). En fråga som servern håller kvar
  spärrar alltså nästa. Specen säger 64 samtidiga anrop som gräns (SPEC-9.3.1) men lovar inte att
  de görs samtidigt.
- Det finns ingen muslåsning och ingen relativ musrörelse: pekaren kommer som en plats i fönstret
  (`POINTER_MOVE`). Förstaperson med fri mus går inte.
- En sida får inte veta sin egen adress, och `net` gäller de origins manifestet räknar upp
  (SPEC-5.2.8). En sida som talar med sin egen server får därför sin origin inskriven när paketet
  publiceras, i manifestet och i modulen, som Studio får sin av `vy-dev`.
- Gränser som spelar in: 30 s för ett helt anrop, 256 MB nät per minut och flik, 8 ms per frame.

## Förslaget i korthet

1. **Rum.** `vy-serve` får rum: ett rum är en omgång av en sidas spel med sina spelare. Servern
   håller rummen i minnet och lämnar ut dem under `/_vy/room/<sida>/`.
2. **Regelmodul.** Spelets regler är en egen WebAssembly-modul utan en enda import. Servern kör
   den instängd, med bränsle och minnestak. Servern har inget spel inbyggt: nästa spel är en ny
   regelmodul bredvid sitt paket, inte en ny server.
3. **Utan tick.** Servern anropar regelmodulen bara när en spelare frågar, och skickar med vad
   klockan är. Reglerna räknar då fram exakt vad som har hänt sedan sist. Ingen tråd, ingen
   timer, ingenting per sekund: ett rum som ingen frågar kostar ingenting.
4. **Fråga och svar.** Sidan skickar sina knapptryck och får rummets läge i samma anrop, ett anrop
   i taget, så ofta svaren hinner komma (som mest ett per frame). Det är vad v0.4.0 kan. Läget
   beskriver rörelse, inte platser: "härifrån, så här fort, från den här tidpunkten". Sidan ritar
   mellan svaren utan att gissa.

## Regelmodulen

En regelmodul är WebAssembly core utan importer, med minnet exporterat som `memory` och de här
funktionerna. `now` är millisekunder sedan rummet öppnades, och varje anrop har ett `now` som inte
är mindre än det förra.

| Export | Betydelse |
| --- | --- |
| `room_abi() -> i32` | kontraktets version, 1 |
| `room_alloc(len: i32) -> i32` | en buffert i modulens minne som värden skriver en fråga i |
| `room_open(seed: i64)` | rummet öppnas; `seed` är rummets enda slump, från serverns slumpkälla |
| `room_join(now: i64, ptr: i32, len: i32) -> i32` | en spelare kommer in; svaret är spelarens plats (0 och uppåt) eller negativt när rummet är fullt |
| `room_leave(now: i64, slot: i32)` | spelaren på platsen lämnar |
| `room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64` | spelarens fråga (dess byte är spelets egna); svaret är `ptr << 32 \| len` till läget som spelaren ska få |

Utan importer kan modulen inte nå klocka, slump, nät, disk eller någon annan sida. Allt den vet
kommer genom anropen. Samma följd av anrop ger därför samma svar, byte för byte, på vilken server
som helst (princip 5), och ett rum kan spelas upp igen ur sin logg.

## Protokollet mellan sida och server

Tre anrop, alla `POST` med binär kropp, under `/_vy/room/<sida>/`:

| Väg | Kropp | Svar |
| --- | --- | --- |
| `join` | rumskod (0–8 tecken, tom = första öppna rum) och det spelet vill veta om spelaren | biljett (16 byte), plats, rumskod |
| `sync` | biljett och spelets fråga | spelets läge |
| `leave` | biljett | tomt |

Biljetten är slump från servern och står i kroppen, aldrig i adressen. En spelare som inte har
frågat på tio sekunder räknas som borta. Ett tomt rum stängs.

## Utan tick: hur reglerna räknar

Tiden är hela millisekunder. Reglerna är skrivna som om världen stegades en millisekund i taget:
varje figur tar sitt steg, varje skott sitt, ringen krymper sin bit, och sedan prövas träffar och
skada. Det är definitionen, och den finns som kod (stegaren) bara i testerna.

Motorn stegar inte. Mellan två händelser rör sig allt rätlinjigt, så motorn räknar ut den första
millisekund där något ändras: en figur når en vägg eller släpper den, ett skott når en figur, en
vägg eller sitt längsta håll, en figur går över ringens kant, någons kraft tar slut, en fas är
över. Dit hoppar den, gör ändringen och räknar nästa. Allt är heltal, så svaret är exakt.

Testet som bär påståendet: motorn och stegaren får samma slumpade knapptryck och ska ha samma
läge i varje jämförd millisekund, byte för byte.

## Arena

- 2–10 spelare i ett rum, sedda snett uppifrån. WASD springer, pekaren siktar, knappen skjuter.
- En ring krymper i steg mot en punkt som slumpas för varje runda. Utanför ringen tar kraften
  slut. Den som står kvar sist vinner rundan.
- En match är fem rundor. Flest vunna rundor vinner matchen, och en ny börjar.
- Den som kommer in mitt i en runda ser på tills nästa börjar. Bottar kan läggas till, så att en
  ensam spelare kan prova.
- Figurerna och världen är egna.

Servern bestämmer allt. Sidan ritar läget, och för den egna figuren räknar den dessutom rörelsen
själv med samma regler direkt när en tangent trycks, och rättar sig efter servern när svaret
kommer. Annars skulle figuren börja röra sig först när svaret har kommit.

## ABI 1.2

Ägaren har sagt ja till att ABI 1.2 byggs (5 december 2026, "Men bygg abi 1.2 också då!"). Den får
två delar, var och en med egen hotanalys i `docs/reviews/` före koden och egna meningar i en ny
bilaga E:

- **En kanal** där servern skickar själv: sidan öppnar den mot en origin i sin `net`-lista, och
  meddelanden kommer som händelser. Med den behöver sidan inte fråga.
- **Muslåsning**: pekaren hålls kvar i fönstret och sidan får musens rörelse i stället för dess
  plats, så att man kan titta runt. Det ger en Arena i förstaperson.

1.2 byggs efter spelets första form, så att kanalen formas av vad spelet behövde. Reglerna och
rummen är desamma för båda sidorna. 1.2 är under arbete tills ägaren fryser bilagan, och ingen
klient släpps före det (CLAUDE.md); under tiden provas den med ett testbygge.

## Vad som är ägarens beslut

- **Frysningen av 1.2**, och därmed nästa släpp (0.5.0).
- **Normativ text för rummen.** Om rummen ska in i `SPEC.md` som en egen del, och om regelmodulen
  ska bindas till paketets signatur med ett fält i manifestet (v0.4.0 avvisar ett manifest med ett
  fält den inte känner, SPEC-4.3.3).

Två förbättringar av klienten som var tänkta som 0.4.1 följer med i 0.5.0: att ett nyare manifest
läses milt, och att en fliks anrop görs samtidigt i stället för i kö.

## Ordning

1. Reglerna (`modules/arena/rules`), med stegaren som facit.
2. Rummen (`crates/vy-room`) och vägarna i `vy-serve`, med hotanalys.
3. Sidan (`modules/arena`), sedd snett uppifrån, för ABI 1.1.
4. Ut på den publika servern.
5. ABI 1.2: hotanalyser, bilaga E, klienten, SDK:t.
6. Arena i förstaperson, för ABI 1.2.
