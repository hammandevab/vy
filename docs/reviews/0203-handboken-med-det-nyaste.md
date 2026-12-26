# Granskning 0203 – Handboken med det nyaste, och guiden till grafikmotorn

Granskat: `07aeda3` och `c843bb5` på grenen `handbok-2`, ovanpå PR #160 (granskad i 0202). Jag skrev inte koden.

**Vad ändrades.** `vy-dev handbook --newest` ger en andra handbok, `docs/BYGGHANDBOK-NY.md`: den vanliga plus det som är under
arbete, en egen sajt på Railway och två 3D-guider. `docs/3d-lager/MOTORN.md` är ny. README och projektmallen visar vägen dit.

**Spec-id som berörs.** Inga ändrade. MOTORN.md återger bilaga D, H, I och L.

**Risk.** Ingen för den som använder klienten. Den som drabbas är nybörjaren: ett fel i texten blir ett spel som inte bygger, eller
en bild där hälften saknas utan att något säger varför.

**Svaret på huvudfrågan.** Med verktygen på datorn går det att göra ett 3D-spel med ljud efter handboken. Med bara Claude, GitHub och
Railway tar det stopp på fynd 1 och 3.

## Fynd

**Rättas före sammanslagning**

1. **Mallen följde inte med** (`mall/`). Texten som `vy-dev new` skriver har ett nytt stycke om handboken, men `mall/CLAUDE.md` saknar
   det. Testet `the_template_is_what_vy_dev_new_writes` kräver att de är lika och blir rött i CI. Mallen är dessutom låst vid
   `4c811a5` från den 24 december. Där finns inte handboken, så länken i det nya stycket skulle ge 404. Där finns inte heller ABI
   1.10: den som kopierar `mall/` och följer del 2 om ljud i rymden (`vy_sdk::sound`) får kompileringsfel. Allt i MOTORN.md finns där.
   *Förslag:* kör `tools/mall.sh` med en uppladdad commit som har de rättade texterna, och låt handboken säga hur man ser att
   projektets `rev` är handbokens commit.
2. **"Har allt" stämmer inte för webbläsaren** (`README.md:27`, `handbook_newest.md:8–10`). Webbvisningen läser aldrig någon
   handkontroll; det finns ingen kod för det i `tools/webb-prov`. En sida som begär `messaging` (Brev) körs inte alls där, urklipp
   beviljas inte, och `net` når bara sajtens egna rum och konton (SPEC-7.2.3, 7.2.6). Ändå lovar handboken handkontroll på en egen sajt,
   och att sidan visas "vad den än är byggd för". Läsaren bygger en styrning som aldrig svarar. *Förslag:* skriv vad som saknas.
3. **Den som inte installerar något får fel arbetsgång** (`handbook_preface.md`, i handboken rad 26–115). Förordet, som assistenten ska
   läsa först, ber människan köra `vy-dev`, `cargo` och `vy-cli`. Det kallar vyber.se "det enkla sättet", fast det inte är påslaget,
   och nämner aldrig Railway. För rum kräver det egen nyckel och DNS, medan del 12 säger att en mapp `room/` räcker.
   `docs/RAILWAY.md` säger inte att det behövs en Claude som kan skriva i repot. Och ingen ser när en bild går sönder: jag gav exemplet
   i MOTORN.md en tom lista gnistor, och `vy-dev build`, den enda kontrollen på Railway, svarade "ok" utan ett ord om felet.
   *Förslag:* ett eget avsnitt först i den nya upplagan om arbetsgången med Railway. Låt senare `vy-dev build` skriva ut sidans logg.
4. **MOTORN.md utelämnar gränser som man går på** (tabellen och "Vad det kostar").
   - `sparks` tar 1–16 384 per anrop och `many` 1–4 096. Tabellen ger bara summan för hela bilden, 65 536. `trail` kräver minst två
     punkter. En eld utan gnistor just då ger alltså ett fel, och allt som skulle ritas efter försvinner.
   - 4 096 gäller `mesh`, `bend`, `many`, `water`, `glass`, `sparks` och `trail` tillsammans, med högst en miljon trianglar och en
     miljon hörn. Tabellen säger det bara om `glass`.
   - Bildens budget i pixlar nämns inte (SPEC-9.3.3). Speglingen och de andra delarna som kostar per pixel räknas dit, och två bilder i
     rad över den stoppar sidan, precis som med bränslet.
5. **Manifestet glöms i båda 3D-guiderna.** Varken MOTORN.md eller del 14 säger att sidan ska ha `"abi": "1.9"` eller mer minne.
   Mallen har `1.0` och 2 MB; Djupet, Hamnen och Ängen har 8 MB. Bygget säger tydligt till om ABI:t. Minnet har jag inte prövat.
6. **Hänvisningar som leder fel i den nya handboken.**
   - Del 13 (rad 3333) länkar till `SPEL.md`. Från `docs/` är det del 11 om Arena, inte del 14. I del 14 pekar länkarna till MOTORN.md
     (rad 3647) och SDK.md (rad 3764) på filer som inte finns. Skriv delens nummer.
   - Del 11, avsnitt 6, säger att "ett ljud kan inte ligga i manifestet". Nästa stycke säger motsatsen, och det är det som gäller från
     ABI 1.10.
   - Förordet säger att anropen står i del 3–8, men här också i del 15–19. Det säger att filen görs av `vy-dev handbook`; det
     ger den andra upplagan. Stycket om spel nämner inte del 13 och 14.

**Kan vänta**

7. **Småsaker i MOTORN.md.** `matter` har också grönt, som är metall. `focus` gör även det som är för nära mjukt. `wind` rör inte en
   `bend`. Molnbildens mörka delar är skuggan. "Ett test ritar den" betyder att SDK:ts låtsasvärd tar emot listan; ingen bild görs.
   Del 14 har andra värden att börja med (`flat` 0,66 mot 0,6, `ink` 1,4 mot 1,2, glöd från 1,1 mot 1,15). "Det mesta kräver `look`"
   kunde säga vilka som inte gör det: `light`, `cut`, `far`, `wind`, `clouds`, `bend`, `many`, `glass`, `sparks` och `trail`.
8. **Mallens text säger emot sig själv** (`scaffold.rs`). Först: "du behöver inget från nätet och ska inte hämta något". Sedan: läs
   handboken på GitHub. Assistenten i Studio når bara projektets katalog och kan inte göra det. Skriv undantaget på det första stället.

## Det som stämmer

- **MOTORN.md mot specen:** ordningen för alla 24 delar, antalen (som summor per bild), vad `look` krävs för där det sägs, 8 bränsle per
  triangel, 8 miljoner per bild, bildernas mått och vad som händer utan grafikkort. Alla startvärden ligger inom gränserna.
- **README om släppt och påslaget:** v0.7.0 är den senaste releasen och har ABI 1.4. v0.8.0 finns inte bland releaserna. Provbygget är
  från i dag, från main. Kopplingen på vyber.se svarar 404, alltså inte påslagen.

**Bevis.** `cargo test -p vy-sdk --test motorn` ger 2 av 2 och `cargo test -p vy-dev --lib handbook` 7 av 7. Jag lät `vy-dev new`
skriva ett projekt och jämförde med `mall/`: bara stycket i fynd 1 skiljer, utom datum och låsning. Projektet byggde utan nät mot grenens
SDK. Med exemplet ur MOTORN.md, sex små bilder och ABI 1.9 i manifestet tog den riktiga körmotorn emot det i 13 bildrutor. Inga
guldbilder ändrades.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Koden skriver bara ut text som redan ligger i programmet. Inget nytt anrop, ingen ny rättighet, inget en
illvillig sida kan använda och inget som bryter mot principerna.

**Inte prövat.** `mall/` med sin egen låsning (den commiten kräver nätet), Docker, Railway, och hur exemplet ser ut som bild. Det röda
testet i fynd 1 är läst och jämfört, inte kört, och att webbvisningen saknar handkontroll är läst i koden.

**Rekommendation.** Slå ihop efter rättning av fynd 1–6. Alla är textrader utom mallen, som ett skript skriver. Fynd 7 och 8 kan vänta.
PR #160 ska in först.
