# PR #208 – Mallen har inloggningen (be89c9cc)

**Vad ändrades.** Mallens två nålar flyttas från `cb8dc8b1` till `4c425398` (dagens main), och
`mall/README.md` får en punkt om inloggning. Ingen kod i mallen ändras.

**Spec-id som berörs.** Inga ändrade. README-texten rör SPEC-7.2.7, 7.2.12 och 8.2.5.

**Fynd (måste rättas).** README säger "Inloggning ingår. Den som besöker sidan loggar in ... Du ställer
inte in något". Det stämmer inte för en ny sajt ur mallen: besökaren får ingen knapp "Logga in".
Webbvisningen visar den bara för en sida som begär `identity` och har egna rum, det vill säga `net`
mot sajtens egen adress (`tools/webb-prov/src/lib.rs`, raderna 595–615; `viewer.mjs`, rad 751).
Mallens `manifest.json` har `abi` 1.0 och bara `ime`. Det som stämmer är att *sajten* tar kontona.
Förslag: "**Inloggning finns färdig.** Säg till Claude att sidan ska veta vem besökaren är; då loggar
man in med sitt Vy-ID från vyber.se. Sajten behöver ingen inställning." Commit-rubriken
"en ny sajt tar Vy-ID av sig själv" är riktig.

**Kontrollerat och rätt.**
- Båda nålarna är samma hela commit, den är spetsen på `github/main` och den gamla är dess förfader.
- `vy-dev host` tar `www.vyber.se` när `VY_ID_TRUST` saknas, och `nej` stänger av
  (`crates/vy-dev/src/host.rs`); `docs/RAILWAY.md` säger samma sak.
- `vy-abi` är oförändrad och `vy-sdk` har bara fått en dokumentationskommentar (`id.rs`).
- Dockerfilens anrop håller: `tools/webb-prov/Cargo.toml` och alla filer som `tools/webb_site.sh`
  nu kopierar finns vid `4c425398`.

**Mindre.** Utan volym loggas besökarna ut vid omstart; README säger inget om det (RAILWAY.md gör det).

**Risk.** Ägaren av en ny sajt tror att inloggning syns direkt och letar efter en knapp som inte finns.

**Bevis.** Läsning av kod och diff. Inga byggen eller tester kördes; att mallens bild bygger vid den nya
nålen är alltså inte prövat här (jobbet `mallen` i `.github/workflows/mall.yml` gör det vid PR).

**Nya beroenden.** Inga i mallen. `vy-serve` vid den nya nålen drar in `ring` (finns redan i låsfilen).

**Hotbild.** En ny sajt litar nu av sig själv på konton från www.vyber.se (redan beslutat på main).

**Rekommendation.** Merge efter att README-punkten skrivits om.

## Efter granskningen

Rättat av den som skrev ändringen: `mall/README.md` säger att man ber Claude om inloggningen, och
`mall/CLAUDE.md` (och `vy-dev new`) säger vad som krävs för att knappen ska visas i en webbläsare: `identity`,
`net` och sajtens adress i modulen.
