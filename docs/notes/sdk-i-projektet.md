# SDK:t ligger i projektet

**Vad.** `vy-dev new` lägger SDK:t i det nya projektet, i mappen `vy/`: `vy-sdk`, `vy-abi` och `vy-rules` utan sina prov,
1,1 MB källkod. Förut hämtade cargo dem ur Vy:s repo, och det är 975 MB med sin historia.

**Varför.** Det första bygget är det första en utomstående möter. Nu tar det från tom mapp till ett signerat spel 10
sekunder här, utan nät och utan att något laddas ner. Den som bygger, en människa eller en AI, har hela SDK:t att läsa
bredvid sin egen kod i stället för att gissa eller hämta det.

**Hur.** `crates/vy-dev/build.rs` samlar filerna när verktyget byggs: den följer `mod` från `lib.rs`, hoppar över det som
bara är för prov och skriver en `Cargo.toml` utan arbetsyta för varje. `crates/vy-dev/src/kit.rs` lägger dem på plats.

- `vy-dev upgrade` byter mappen mot SDK:t i den `vy-dev` man har, och `ARG VY` i `Dockerfile` med den. Ett projekt som
  hämtade SDK:t ur git förs över på samma sätt. En mapp `vy/` som inte är vår rörs inte.
- Saknas mappen lägger `vy-dev build` dit den och säger det.
- `vy/LAS-MIG.md` säger vilken commit SDK:t är från.
- `--sdk <checkout>` är som förut. Byggtjänsten har sitt eget SDK och får inte mappen.

**Vad det kostar.** `vy-dev` blir 1,1 MB större, och de två mallarna i repot får var sin kopia, som byts när `tools/mall.sh`
körs. En rättning i SDK:t når ett projekt först när någon kör `vy-dev upgrade`; det var så förut också, med `rev`.

**Inte prövat här.** Windows och macOS (jobben i CI gör det), och Railways bygge av en mall med mappen i.
