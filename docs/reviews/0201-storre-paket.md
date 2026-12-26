# Granskning 0201 – Ett paket får bära 192 MB filer

Granskat två gånger: först ett tak på 256 MB, sedan grenen paketgrans2 mot `e7928c0`. Jag skrev inte koden. Mina prov är
borttagna.

**Läget nu.** Inget som måste rättas före merge är kvar. Fem av åtta fynd är lösta och tre får vänta.

**Vad ändrades.** Taket för ett pakets alla bilder och filer går från 128 till 192 MB. En enskild fil får fortfarande vara
högst 32 MB och modulen 8 MB. Klienten håller också färre kopior av sidan i minnet när den hämtar och startar den.

**Spec-id som berörs.** SPEC-4.1.5 är ändrad. Talet är också rättat i löptexten i L.32 och M.4. Inget fryst är rört:
ändringarna ligger i §4 och i bilaga L och M, som är under arbete.

**Risk.** En sida som följer specen går inte att öppna i fönstret, eller en främmande sida tar för mycket av datorns minne.

## De åtta fynden

| Fynd | Läge |
| --- | --- |
| 1. Fönstret kunde inte öppna en sida nära taket | Löst |
| 2. Det gamla talet stod kvar på tre ställen, och två tester föll | Löst |
| 3. En främmande sajt kunde få klienten att ta 1,1 GB innan signaturen är prövad | Löst |
| 4. Fliken höll sidan i två exemplar medan den laddades | Löst |
| 5. Klienten ger varje hämtning 30 sekunder | Öppet |
| 6. En äldre klient säger inte att en nyare behövs | Öppet |
| 7. Långsamma besökare kan låsa servern | Öppet |
| 8. Texter med det gamla talet | Löst |

**Lösta**

- **1. Därför är taket 192 och inte 256.** Fönstret skickar hela sidan till fliken i ett meddelande på högst 257 MB. Med 256 MB
  filer kom den aldrig fram. Nu ryms en sida vid alla sina tak, det den har sparat (16 MB) och 4 MB till. Provat med klientens
  egen kod: 8 + 192 + 16 MB kommer fram. En kontroll i `vy-shell/src/tab.rs` fäller bygget om taken glider isär. Ska taket
  högre en gång till måste filerna skickas var för sig.
- **3 och 4. Färre kopior väger upp det högre taket, utom under en kort stund när sidan kommer till fliken.** Mätt vid taket,
  i MB:

  | | 128 MB, före | 192 MB, nu |
  | --- | --- | --- |
  | Klienten hämtar ett helt paket, första besöket | 450 | 241 |
  | Samma paket igen, och servern skickar allt på nytt | 588 | 437 |
  | Fliken när sidan kommer | 274 | 402 |
  | Fliken medan sidan startar | 274 | 202 |

  Vid ett nytt besök finns den gamla och den nya kopian samtidigt, därför 437. Svaren sparas fortfarande på disk även när de är
  större än cachens tak på 64 MB, och tränger då ut andra sidors (granskning 0185, fynd 5).
- **Den nya läsningen av cachefilen är rätt.** Jag jämförde den med den gamla på 2,6 miljoner trasiga filer och 6,3 miljoner
  avklippta. De svarade lika varje gång, utan panik. Filen är byte för byte som förut, så en äldre klients cache går att läsa.

**Öppna**

- **5. Tiden.** Från `vy-serve` hämtas filerna en och en, och då räcker 9 Mbit/s. Ligger sidan som ett enda paket på en vanlig
  filvärd krävs 54 Mbit/s för 192 MB (räknat; förut 36). Säg det i guiden till den som gör en stor sida.
- **6. Äldre klienter.** De nekar sidan innan någon fil hämtas, om den kommer från `vy-serve`. Rubriken är "Sidan kunde inte
  hämtas", och under den står på engelska att resurserna är för stora. Ingenting säger att en nyare klient behövs, och sidans
  reservtext visas inte. Det gäller också v0.7.0, som tar 32 MB. Nästa klient kan pröva versionen före storleken.
- **7. Servern.** Hämtar flera långsamma besökare hela paketet samtidigt slutar den svara: vid 6 för 100 MB och vid 5 för 200 MB.
  Den tog då 1,2 GB. Det är resten av fynd f1 i granskning 0200. Servern håller dessutom varje sida både packad och uppackad,
  och gamla versioners filer tills den startas om (läst). Rätta det innan en stor sida läggs ut.

## Annat jag tittade på

- **En fientlig sida** på 10 KB packas upp till 208 MB i klienten och stannar där, alltså vid taket. Vad manifestet säger prövas
  före första filen.
- **Webbvisningen** har ljudfilerna i två exemplar. Den kan därför hålla 384 MB utöver sidans eget minne och bilderna, tills
  sidan stängs (räknat; förut 256). Där hämtas det mesta medan sidan körs. Klienten med fönster hämtar allt först, omkring
  32 sekunder för 192 MB på 50 Mbit/s (räknat).
- **Användares egna sidor** på sajten och byggtjänsten har egna, lägre tak som inte ändras. Handboken anger dem rätt.
- **Testet `spec_4_1_3_size_limits`** håller gränsen för manifestet: exakt 192 MB godtas, en byte mer nekas. Vägen till fliken
  hålls av kontrollen i fynd 1. Inget test håller minnet i fynd 3 och 4.

**Bevis.** `vy-manifest`: 40 av 40. `vy-proto`: 56 av 56. `vy-serve` var grön i första omgången och är inte ändrad sedan dess.
`spec_trace.py`: 462 av 462. Formatet är rätt. Mätningarna gjordes i Linux med klientens egna funktioner. Inga guldbilder
ändrade.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. En främmande sida kan packa upp till mer än förut (208 MB), men toppen vid hämtning är lägre. Ingen ny
ABI-import. Hotanalyserna har det nya talet.

**Inte prövat.** Jag hann inte bygga `vy-shell`, så kontrollen i fynd 1 är räknad för hand och dess tester är inte körda. Inte
heller ett riktigt fönster, Windows, macOS, webbläsare eller telefoner. Clippy och resten av sviten kör CI.

**Rekommendation.** Merge när CI är grön. Rätta fynd 7 innan en stor sida läggs ut på sajten.
