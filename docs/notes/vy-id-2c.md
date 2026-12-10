# Vy-ID steg 2: frågan i klientens egen rad

Gren `vyid4`, ovanpå `vyid3` (`docs/notes/vy-id-2b.md`). Det är det sista fyndet från granskning
0069 (fynd 10), som fick en egen ändring för att den flyttar på det användaren ser.

## Vad som var fel

Frågan "får sidan veta vem du är?" låg som en gul rad över sidans översta 40 punkter, och
inloggningsrutan över sidans övre högra hörn. En sida kunde inte rita över dem medan de visades.
Men när de inte visades ritade sidan där, och kunde måla samma gula rad på samma plats och låta
den leda till en falsk ruta med ett lösenordsfält. SPEC-G.2.5 sade att frågan står "i klientens
egen yta, som sidan inte kan rita över". Det var sant på fel sätt.

## Vad som ändrades

- **Frågan står i klientens rad.** En fråga om identitet (med eller utan inloggning) ritas över
  adressraden, från kant till kant: en gul ruta med två rader text och de två svaren. Första
  raden säger vilken sajt som frågar, andra vad sajten får veta eller att ingen är inloggad.
  Raden under flikarna är det enda en sida aldrig kan rita på.
- **Sajten nämns alltid.** Adressen syns inte medan frågan står där, så första raden nämner
  sajten vid varje bredd, med slutet av namnet när namnet är långt.
- **Ett klick på frågan når bara dess två svar.** Det som ligger under (bakåt, framåt, ladda om,
  adressfältet, märkena, knappen) går inte att klicka på genom den. Tangentbordet fungerar som
  vanligt, och den som börjar skriva en adress (Ctrl+L) får adressfältet tillbaka så länge.
- **Rutan hänger under raden** och flyttar sig inte när en fråga kommer eller går. Knappen
  "Vy-ID" lyser blått medan rutan är öppen.
- **Adressfältet visar en lång adress från rätt håll** (fynd 5, andra halvan): värden hel och
  sökvägen kapad när det räcker, annars slutet av värdens namn.
- **SPEC-G.2.1 och G.2.5** säger var frågan står, som den nu står.

De andra frågorna (nät, urklipp, rensa lagring) ligger kvar över sidans övre del. De leder inte
till något lösenord, och de är inte nya.

## Beslut

- **Hela raden, inte bara adressfältet.** I fältet får frågan inte plats bredvid knapparna i
  ett vanligt fönster. Över hela raden får den plats ner till 480 punkters bredd.
- **Rutan flyttades inte upp i raden.** Den är 340 × 268 punkter och ryms inte där. Det som
  skyddar den är att den bara öppnas från raden, att sidan inte får några tangenter medan den är
  öppen, och att knappen lyser. En sida som ritar en falsk ruta och får någon att skriva i den
  kan ingen klient hindra; hotanalysen säger det (punkt 16).

## Inte gjort, inte prövat

- Ingen har sett frågan i ett riktigt fönster. Bilderna är ritade av klientens modell utan
  fönster.
- GL-vägen i fönstret: frågan ritas i klientens egen bild, som resten av raden, och sidan under.
  Det är samma väg som adressraden tar, men den här ändringen är inte körd där.
- Skärmläsare når inte frågan.
