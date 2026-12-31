# PR #176 – Första sidan börjar med flaggskeppen

Granskad commit: **9729518e**, mot 66b996fd.

**Vad ändrades.** Har sajten filen `flagships.json` visar första sidan de spel den nämner, stora och först, sedan utvalda
egna sidor, vägen till en nyckel och nedladdningen. Listan med alla sidor flyttar till `/exempel`. Bilden fyller i filen ur `sajt/`.

**Spec-id som berörs.** Inga. Klienten, ABI:t och det en klient hämtar är orörda.

**Risk.** Liten för säkerheten. Är något fel ser besökaren en sämre första sida; paketen går att hämta som förut.

**Fynd.**
1. *Hög, ägarens beslut:* PR:en lägger två spels namn, bilder och adresser i ett offentligt repo. Ägarens ja till det, för
   båda spelen, syns inte i PR:en och ska finnas före merge. Grenen är redan pushad: ett nej kräver att den tas bort.
2. *Medel:* länken "Alla sidor" längst ner på varje pakets reservsida och på 404-sidan går till `/`
   (`html.rs:322` och `:641`). Med flaggskepp finns listan inte där. Kalla länken "Till första sidan", som är sant på alla sajter.
3. *Medel:* `docs/RAILWAY.md` är skriven för den som bygger ur `mall/`. Där heter mappen `/sajt`, inte `/srv`, mallens
   `Dockerfile` kopierar ingen `flagships.json`, och dess Vy (89ff809b) känner inte filen. Den som följer texten får den
   vanliga sidan. Skriv vilka rader som ska in i `Dockerfile`, och från vilken Vy det gäller. Samma text står i `BYGGHANDBOK-NY.md`.
4. *Medel:* rubrikerna. På första sidan är Brev en `h3` direkt efter sista flaggskeppets `h2`, så en skärmläsare hör Brev
   som en del av det spelet. På `/exempel` följer `h3` på `h1`. Låt `card` ta rubriknivån, som `every` gör: `h2` på båda.
5. *Litet, bör rättas:* inget test läser `sajt/flagships.json`. Ett stavfel där ger den gamla första sidan och en rad i
   loggen, och bygget är grönt. Pröva den riktiga filen mot bilderna i `sajt/`: alla poster ska komma med.
6. *Litet:* länken "Öppna i VyberWeb" heter "Öppna NAMN i VyberWeb" för hjälpmedel. Den synliga texten ska ingå i namnet
   (WCAG 2.5.3), annars kan röststyrning missa den. Skriv "Öppna i VyberWeb: NAMN".
7. *Litet:* `/exempel` går före ett paket med samma namn i en webbläsare; på `/bygg` och `/konto` vinner paketet. Skadan är
   liten: VyberWeb får paketet, och sajten har inget sådant. Låt paketet vinna här också.
8. *Litet:* knappen "Hämta din nyckel" leder till en sida vars första avsnitt heter "I Claude-appen, utan nyckel".
   `docs/bygg/README.md:1126` säger fortfarande "Gör en nyckel", och två knappar säger "Bygg med Claude".
9. *Petitess:* en trasig post skriver en rad i loggen vid varje besök. Modulens och `PREVIEW_PREFIX` kommentarer säger att
   bilderna är `.png` och att `/` har alla paket. Vägran av `..` prövas för `.png` men inte för `.webp`.

**Bevis.**
- `cargo test -p vy-serve --lib -- html flagships previews`: 8 gröna. Resten av sviten och bilden är inte körda här; CI pågick.
- Fälten i filen skrivs genom `escape`. Adresser måste börja med `https://` och `vy://`; bildens namn går genom `package_name`
  och filen måste finnas i `previews/`. `javascript:` och `../` prövas i testet och utelämnas.
- CSP:n är oförändrad: inget skript, inget från en annan sajt. `.webp` har samma namnkontroll, ETag och cachetid som `.png`.
- Utan filen är första sidans innehåll detsamma, läst rad för rad; bara stilmallen är längre, och `/bygg` har ny titel. Filen
  läses vid varje besök, vilket är litet bredvid genomsökningen av paketen som redan görs då.
- `Dockerfile`: `set -eu` gäller hela steget, så `test -s` stoppar fortfarande bygget fast raden nu slutar med `;`.
- Spelens webbsidor svarar och startar visaren, och Brev kräver VyberWeb. Raden om lyktan i det första spelet är inte
  kontrollerad, och granskaren har inte sett sidan i en webbläsare.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. **Rekommendation.** Merge efter 1 till 4.

## Uppföljning (byggaren)

| Fynd | |
| --- | --- |
| 1 | Ägaren bad om det den 30 december: "länkar till dessa 2 på hemsidan som flaggskepp". Namnen och adresserna står på den publika sajten, och därför också i filen som gör den. Inget annat om spelen står här. |
| 2 | **Rättat.** "Till första sidan". |
| 3 | **Rättat.** Avsnittet ligger i `docs/RELEASING.md`, som handlar om den publika servern. |
| 4 | **Rättat.** `card` får sin rubriknivå: `h2` under flaggskeppen och på `/exempel`. |
| 5 | **Rättat.** `the_public_sites_flagships_are_whole`. |
| 6 | **Rättat.** |
| 7 | **Rättat.** Ett paket som heter `exempel` är det som visas. |
| 8 | **Rättat** i guiden och `konto.mjs`. Ordningen på `/bygg` är kvar: för de flesta räcker länken i Claude-appen, och rubriken säger det. |
| 9 | `..` prövas. En trasig post loggas vid varje besök tills den rättas; testet i fynd 5 håller den publika filen hel. |
