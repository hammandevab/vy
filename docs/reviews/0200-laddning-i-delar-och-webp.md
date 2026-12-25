# PR #158 – Laddning i delar, WebP och ett block som växer

Granskat två gånger: först `d0d59df` mot `b949b86`, sedan rättningarna `328bc55` och `134de05`. Jag skrev inte koden.
Mina prov är borttagna.

**Läget nu.** Inget som måste rättas före merge är kvar. Fem av åtta fynd är lösta och tre är delvis lösta. Rättningarna
gav tre nya, mindre fynd.

**Vad ändrades.** Webbvisningen hämtar en sidas filer var för sig, och de som manifestets `later` pekar ut
kommer medan sidan körs; sidan frågar med `res_ready`. Klienten avkodar WebP, och SDK:ts allokator tar ledig
plats innan den ber om nya sidor.

**Spec-id som berörs.** Nya: SPEC-7.3.3, SPEC-M.4.1–M.4.4. Ändrad: SPEC-8.1.2 (`later`). Inget fryst är rört.

**Risk.** En stor sida stannar eller blir utan sina filer, eller besökare med långsamt nät stänger ute de andra.

## De åtta fynden

| Fynd | Läge | Prov efter rättningen |
| --- | --- | --- |
| f1. En långsam besökare låste sajten | Delvis löst | Åtta långsamma hämtningar: en annan får svar på 4 ms. Taket finns kvar, se nedan. |
| f2. En sen fil stoppade en 3D-sida efter 10 s | Löst | En bild hölls i 12 s och sidan gick vidare. Inget test i trädet håller det. |
| f3. Fyra saknade filer stoppade resten | Löst | Alla 20 andra kom. Se dock f9. |
| f4. En WebP på 1 × 1 pixel tog 1 GB | Delvis löst | Den nekas nu direkt. En större bild kan fortfarande, se nedan. |
| f5. Hämtningen säger något om sidan | Delvis löst | Specens mening stämmer nu. Hotanalysen räknar för lågt, se nedan. |
| f6. En fil som aldrig blir rätt hämtades för alltid | Löst | Den hämtas en gång. En stannad sida slutar fråga. |
| f7. Prov saknades för sena filer | Löst | `spec_m_4_4_*` och fallet `later`. |
| f8. Småsaker | Löst | Se dock f10. |

## Det som återstår av f1, f4 och f5

- **f1: taket är lågt för stora filer.** Platsen räknas alltid tillbaka, och servern hämtade sig varje gång. När 256
  sändningar eller 256 MB är på väg skickar arbetstrådarna själva, som förut, och då kan sajten låsas igen.
  Med filer på 31 MB gick 11 långsamma hämtningar bra, men vid 12 kom inget svar. Med hela paket på 93 MB gick 5 bra,
  men inte 6. Före rättningen räckte fyra. Minnet nådde då 1 GB. Förslag: dela filens byte i stället för att kopiera
  dem till varje svar. Då behövs inget tak i byte.
- **f4: `webp.md` säger för lite om minnet.** Där står "flera hundra MB". En giltig bild på 1 900 × 1 900 pixlar och
  16 MB tog 1 061 MB, och processen dog under flikens gräns i Linux. Gränsen finns inte heller överallt: macOS ser
  efter minnet bara medan sidan laddas (SPEC-9.3.10), och webbvisningen och `vy-cli` har ingen flikprocess.
- **f4: en riktig bild kan nekas, men sällan.** Pixlarna räcker aldrig till: rent brus blir 4,00 byte per pixel, och
  gränsen är 5. Men en liten bild med över 256 KB färgprofil eller redigeringshistorik nekas, och det syns först när den
  ritas. Förslag: räkna bara bildens eget stycke i filen, inte hela filen.
- **f5: det är mer än sju bitar.** En sida kan också göra sina bilder långsamma, och då dröjer nästa fråga till
  servern. I ett prov i Node med en ersatt Worker kom 12–13 frågor per 160 ms när sidan var långsam och 26–33 när den var
  snabb. Skriv det i hotanalysen, eller låt nästa hämtning börja utan att vänta på Workern.

## Nya fynd

**Bör rättas**

- **f9. En fil som misslyckas en gång hamnar sist** (`vy-webb.mjs:169`). Det var mitt eget förslag i f3, och det var
  ofullständigt. Ett tillfälligt fel på fil 3 av 600 gör att den hämtas om som nummer 601, efter allt annat. En fil som
  sidan har bett om först tappar också sin plats. Förslag: `parts.unshift(part)` när väntan är slut. Prövat i en kopia:
  filen kom som nummer 17, och fyra saknade filer stoppade fortfarande ingen.

**Anmärkningar**

- **f10. SPEC-M.4.2 pekar fel.** Den nya meningen om `dl_cut` står före "Det är det enda undantaget från SPEC-L.32.2:s
  sista mening", så att "Det" nu syftar på den. Flytta den sist, innan bilagan fryses.
- **f11. Servern tappar en arbetstråd om systemet inte ger en ny tråd** (`lib.rs:1793`). `std::thread::spawn` avbryter då
  den tråd som frågar, och ingen startar den igen. Förslag: `Builder::spawn`, som ger ett fel i stället. Läst, inte
  prövat.
- En enda anslutning som ställer sju frågor i rad och inte läser svaren låser servern. Så var det redan före PR:en.
- Raden ovanför sidan säger fortfarande ingenting när en fil dröjer av något annat än 404.

**Bevis.** `fetchParts` klarade 20 000 slumpade nät: den slutade aldrig för tidigt, hängde aldrig, hoppade inte över
någon fil och gav ingen två gånger. 1 740 av dem hade en sida som stannade under tiden. De nya och berörda testerna i
`vy-serve`, `vy-proto`, `vy-render` och `vy-runtime` är gröna, liksom den frysta texten och `spec_trace.py` (462 av
462). Från första granskningen: 8 miljoner muterade WebP-filer utan panik, och `realloc` höll i 3 miljoner slumpade steg.
Inga guldbilder ändrade.

**Nya beroenden.** `image-webp` 0.2.5, som drar in `byteorder-lite` och `quick-error`. Motiveringen i `webp.md` håller.

**Hotbild.** Ny ABI-import: `hotanalys-filer-medan-sidan-kors.md`. Den stämmer utom i f1 (taket) och f5.

**Inte prövat.** `granskning.mjs` och Chrome, ett riktigt grafikkort, macOS, Windows och en server bakom en proxy.
Guldbilderna och hela sviten kör CI.

**Rekommendation.** Merge när CI är grön. Ta helst f9 och texten i f4 i samma PR, för de är små. f5 och f10 ska vara
klara innan bilagan fryses. Resten av f1 och f11 kan bli en egen PR.

**Efter granskningen** (rad från den som skrev koden): f9, f10, f11 och texterna i f4 och f5 är rättade i `81fc3a4` och commiten före.
Kvar till en egen PR är resten av f1: att dela filens byte i stället för att kopiera dem till varje svar.
