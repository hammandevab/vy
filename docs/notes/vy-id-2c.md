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

## Efter granskning 0070

Granskningen (`docs/reviews/0070-fragan-i-raden.md`) fann tio saker. Nio är rättade här, och
granskarens röda tester för dem är gröna och inte längre ignorerade. Den tionde (fynd 9) är ett
beslut, som står sist.

1. **En fråga som väntat gömd gick att besvara i samma ögonblick som den syntes.** Två klick på
   knappen "Vy-ID" kunde ge sidan identiteten. Nu räknas tiden från att frågan syns: varje gång
   den kommer tillbaka från bakom adressfältet räknas den som ny, och ett ja gäller först efter
   0,7 s i sikte (`watch_row`). Granskaren föreslog också att svaren inte ska stå över något
   som går att klicka på. Raden har inget sådant ställe, så regeln blev en annan: ett ja räknas
   inte medan pekaren står kvar där den stod när frågan kom fram. Ett andra klick på knappen
   "Vy-ID", som frågan har lagt sig över, är därför aldrig ett ja, hur sent det än kommer
   (`spec_11_3_8_a_click_where_the_pointer_stood_is_no_yes`). Undantaget är en fråga som följer
   på ett svar: den som har svarat "Logga in" och sedan får frågan om sidan, eller svarar på
   två frågor i rad, har pekaren kvar på svaret och ska inte behöva flytta den
   (`spec_8_2_3_a_capability_question_stands_in_the_row_and_arms_late`, som då hette
   `..._overlays_and_arms_late`, höll emot den första versionen av
   regeln, som inte hade undantaget).
2. **Ett långt namn kapades mitt i ett ord**, så att `xxxxstorbanken.test` blev
   "…storbanken.test". Nu kapas ett namn bara vid en punkt, och behåller minst sina två sista
   led: `….annan.test`. Ett led som ensamt är för långt visas med sin början:
   `xxxxxxxxxx….test` (`host_tail`). Adressfältet följer samma regel.
3. **Adressfältet visade bara början av en lång adress när man skrev i det.** Nu följer fältet
   markören, så Ctrl+L visar slutet av adressen.
4. **Under 480 punkters bredd kapades frågan.** Raden har inte plats för frågan där. Fönstret är
   därför aldrig smalare än 480 punkter (det var 320), och vid 480 får båda raderna plats hela,
   också för det längsta kontonamnet: då säger andra raden "Namn, kontonummer, ID-tjänst." utan
   själva namnet.
5. **En sidas märken tog adressens plats.** Nu får adressen först den plats den behöver för att
   säga vems sajten är. Märken som inte ryms viks ihop till ett antal ("+3"), och knappen
   "Vy-ID: namn" krymper till "Vy-ID". Märkena klienten alltid visar (låst mus, ljud,
   otillgänglig, begränsat läge) viker inte.
6. **Rutan flyttade sig 40 punkter** när sökfältet var öppet och en fråga kom. Nu hänger rutan
   alltid på samma plats. Sökfältet stängs när rutan öppnas, och rutan stängs när användaren
   börjar söka (Ctrl+F), skriva en adress (Ctrl+L) eller öppna en ny flik (Ctrl+T): det som
   skrivs hamnar alltid i ett fält som syns.
7. **I ett smalt fönster kunde rutan stå öppen utan något tecken i raden.** Nu ger knappen inte
   upp sin plats medan rutan är öppen.
8. **Knappen kapade sin text medan den lyste.** Den är nu lika bred tänd som släckt.
10. **Texterna.** SPEC-G.2.5 säger att frågan inte visas medan en adress skrivs och när ett ja
    räknas. Den nya SPEC-11.3.8 har klientens mått: minsta fönster, hur ett långt namn visas, de
    0,7 sekunderna. Guiden och provbyggets instruktioner säger inte längre att varje fråga nere
    i sidan är falsk. Hotanalysen har tre nya punkter (17 till 19) och säger i punkt 5, 6 och 16
    vad som faktiskt hålls.

Smått ur granskningen: pekaren är en pil över frågan, inte ett textstreck. Kommentarerna i
`chrome.rs` säger var frågan står.

### Granskarens tester som ändrades

Tre av granskarens tester utgick från något som fynden själva ändrade. Vart och ett säger i sin
kommentar vad som ändrades:

- `review_0070_the_question_is_whole_in_any_window` prövade bredderna 320 till 480. Beslutet
  blev ett minsta fönster, och testet prövar nu från det (480 till 600).
- Samma test och `review_0070_the_first_line_names_the_site_from_480_up` kände igen sajten på
  namnets sista tolv tecken. Efter fynd 2 känner de igen den på en av formerna `host_tail` ger.
- `review_0070_the_address_field_shows_the_host_before_the_path` väntade sig
  `vy://…ample.attacker.test`, kapat mitt i ett led. Nu `vy://….attacker.test`.

### Beslut

- **Fynd 9: lösenordet ska skrivas i klientens egen yta.** Rutan ligger kvar över sidans övre
  högra hörn i den här ändringen, och granskarens röda test står ignorerat. Nästa ändring
  flyttar inloggningen upp i klientens rader, och i samma ändring flyttas frågorna om nät,
  urklipp och lagring till raden, som granskaren föreslår: då står allt klienten frågar på ett
  ställe, där ingen sida ritar. Bilaga G ska inte frysas före det.
- **Minsta fönster 480 punkter** i stället för en fråga på fler rader. Raden är 44 punkter hög
  och har två rader text. Ett fönster som systemet ändå gör smalare kapar raderna i slutet.
- **"Neka" räknas genast**, som förut. Frågan står nu över klientens egna knappar, så ett klick
  på väg mot "bakåt" i det ögonblick frågan kommer kan bli ett nej. Det tas tillbaka med märket
  `identity`. Att låta också ett nej vänta 0,7 s är möjligt; jag har inte gjort det.

### Provbygget

`windows-prov` föll på `main` efter PR 21: Intyg byggdes med `--origin`, som `vy-publish` vägrar
för en sida utan nät. Rättat i den här grenen (`d70faf0`) och kört för hand på grenen: hela
arbetsflödet är grönt, också steget som kör `Prova Vy-ID.cmd` på GitHubs Windows-maskin.
