# Hotanalys: handkontroll och pekskärm i webbvisningen (W6)

SPEC-7.2.9 och SPEC-7.2.10, och ett undantag i SPEC-L.33.3. Ingen ny import, ingen ny händelse, ingen
ny capability. Skriven av byggagenten. Det som gäller handkontrollen i sig står i
`hotanalys-handkontroll.md`, och det som gäller låset i `hotanalys-webbvisning.md`, "W4 steg A".

## Vad

1. Webbvisningen läser användarens handkontroll med webbläsarens Gamepad API och ger sidan dess läge.
2. På en pekskärm ritar webbvisningen själv en handkontroll ovanpå sidan, och svarar själv på sidans
   begäran om muslåset: ett finger är ingen mus som webbläsaren kan låsa. Tummens drag blir
   `POINTER_DELTA`, och ett kort tryck på fri yta blir ett klick.

## Vem kan missbruka

- **En sida som vill låna ett tryck.** Ljud, lås, urklipp och identitet kräver ett tryck av
  användaren. En kontroll som webbvisningen ritar själv skulle kunna räknas som ett tryck utan att
  någon har rört den.
- **En sida som vill hålla kvar användaren.** Under låset har kontrollen hela skärmen, och en telefon
  har ingen Escape.
- **En sida som vill se ut som webbvisningen.** Raden ovanför sidan är dold medan man spelar. En sida
  kan rita en egen rad, en egen kontroll eller en egen fråga på samma plats.
- **En sida som skriver på webbvisningens knappar.** Med `touch` i manifestet (SPEC-8.1.2) väljer sidan vilka
  knappar som ritas och vad som står på dem, i ett lager där en sida annars inte kan rita. Texten kunde
  låtsas vara webbvisningens egen.
- **En sida som vill känna igen telefonen.** Var knapparna ligger, hur stor tummen är eller att det är
  en pekskärm säger något om den som håller den.
- **En sida som läser en riktig handkontroll** när den inte ska, eller får veta vilken den är.

## Hur begränsas det

- **Inget tryck som ingen har gjort.** Webbvisningen skickar aldrig något av sig självt: knapparna är
  nere bara medan ett finger är på dem, och RB, som ligger kvar till nästa knapp, går ned först när
  den knappen trycks. Kärnan räknar en knapp på kontrollen som ett tryck för ljud och för inget annat
  (SPEC-L.33.5), också på den ritade. Den första beröringen gör bara att läget är sidans (SPEC-L.33.3)
  och är inget tryck för något. Klicket på fri yta är ett finger som användaren satte ned och lyfte.
- **Låset prövas som förut.** Sidan får det bara efter ett tryck inom 1 s och efter det senaste
  släppet, med fliken synlig, dokumentet i fokus och ingen fråga framme (`lockRules`, SPEC-E.2.7),
  och kärnan prövar samma sak själv. Webbläsarens egen gest krävs inte här, för webbläsaren låser
  ingenting: en sida får inget den inte kunde få med en mus.
  Sekunden räknas från trycket. Ett tryck som sidan inte har svarat på än räknas också efter den: en
  upptagen sida får trycket senare än det gjordes, och kärnan prövar det då själv, med sin egen klocka.
- **Utgången kan sidan aldrig täcka.** Knappen i hörnet ligger i webbvisningens dokument, över
  kontrollens lager och över canvasen, och sidan ritar bara i canvasen. Den står framme så länge
  låset gäller och släpper det som Escape gör (`b = 1`), och ett nytt lås kräver ett nytt tryck.
  Telefonens egna sätt att lämna en sida är orörda: under det egna låset frågar webbläsaren först bara
  om en tangent har tryckts, alltså där Ctrl+W kan ha menats för spelet. En flik som döljs eller ett fönster som tappar
  fokus släpper låset med `b = 2`.
- **Raden.** Frågor (SPEC-11.3.8), koden för Vy-ID och att sidan har stannat tar alltid fram den
  riktiga raden över sidan, också mitt i spelet, och frågan om identitet släpper låset först. En sida
  kan rita något som liknar raden, som den alltid har kunnat i sin egen yta, men inte täcka den och
  inte få något av att någon trycker på dess bild: webbvisningen tar inga lösenord och ett ja räknas
  bara i den riktiga raden. Kvar är att en ritad fråga kan lura någon som inte vet det. Därför står
  hörnets knapp alltid kvar på samma plats.
- **Ett ja som ingen menade.** En fråga kan komma där ett finger just trycker, om och om igen, för att
  sidan bad om det. Med en mus räknas ett ja då först när pekaren har flyttats; ett finger flyttas
  alltid genom luften, så varje nytt tryck vore en flytt. Därför räknas ett finger som flyttat först när
  det trycker minst 60 pixlar från varje ställe i raden, eller intill den, där det trycktes de senaste tre
  sekunderna före frågan. Ligger trycket utanför raden börjar frågans tid om. Raden säger att man ska
  trycka på ett annat ställe först, så att ett menat ja inte ser trasigt ut. Kvar är den som sidan har fått
  att trycka växelvis där Tillåt kommer och långt därifrån, långsammare än frågans tid: det andra trycket
  ser ut som ett menat, som en mus som flyttas. Kvar är också någon som trycker på Tillåt utan att läsa.
- **Frågan syns hel.** Medan raden frågar, eller visar en kod, är allt annat i den borta utom ljudets
  märke, och den är så hög som orden behöver, från 360 pixlars bredd.
- **En dator med pekskärm.** Ett tryck med en mus släpper det egna låset, och från en mus eller en tangent
  är låset webbläsarens igen och raden på sin plats.
- **Ljudets märke** (SPEC-F.2.8) står i hörnet när raden är dold, och tystar sidan därifrån.
- **Lite text, på en knapp.** Sidan får skriva högst tio tecken på var och en av de fjorton knapparna, utan
  styrtecken och utan tecken som inte syns, vänder textens riktning eller staplas på ett annat, som text och
  aldrig som HTML (`textContent`), på knappens vanliga plats och i dess form. Det som inte får plats klipps vid
  knappens kant (`served.mjs` mäter det med tio W). Den
  kan inte flytta en knapp, göra en egen eller skriva utanför dem, och aldrig i raden, där allt som
  webbvisningen frågar står. Hörnets knapp är inte sidans och ritas alltid. En knapp som sidan har valt bort
  finns inte, så den kan inte tryckas av misstag.
- **Lite om telefonen.** Sidan får fjorton bitar, en spak i 127 steg och en rörelse. Den får inte veta var
  knapparna är, hur stor tummen är eller hur många fingrar det är. Men att det är den ritade kontrollen kan
  den räkna ut: bara den ger en spak före någon knapp (SPEC-L.33.3), och dess rörelse går i steg om 2,6.
  Alltså att det är en pekskärm. Fönstrets storlek, som säger nästan detsamma, vet den sedan ABI 1.0.
- **Den riktiga kontrollen** läses bara medan fliken visas, dokumentet har fokus och raden inte frågar
  något, och bara de fyra första med webbläsarens standardlayout. Namnet på den läses aldrig. Vilan
  och stegen är klientens (SPEC-11.3.14), så en sliten spak går inte att känna igen.
- **Användaren bestämmer.** Knappen "Knappar" i raden slår av den ritade kontrollen, och valet sparas
  i webbläsaren för den sidan. Helskärm slår bara användaren på.
- **CSP:n är oförändrad**, och inga nya filer serveras.

## Helskärm och raden som ligger dold (SPEC-7.2.15)

- **Vad en sida skulle vilja göra med det:** rita en egen rad som ser ut som webbläsarens eller sajtens, när ingen riktig
  syns. Den kan inte ta sig till helskärm själv: bara webbvisningens egen knapp och webbläsarens F11 gör det.
- **Vad som alltid syns:** webbvisningens knapp i hörnet när musen inte är låst, svagt men aldrig borta, i ett lager som
  sidan inte kan rita över; och sajtens värd med orden om låset när den är det. Frågan om vem användaren är tar alltid fram
  raden, och ett ja räknas som i SPEC-11.3.8.
- **Escape.** Webbvisningen ber om tangenten bara i en helskärm som användaren gick till med knappen. Den släpper alltid
  muslåset. Hålls den ned lämnar webbläsaren helskärmen, och det avgör webbläsaren själv. Sidan får aldrig den Escape som
  släppte låset (SPEC-E.2.4).
- **Vägen till ett annat fönster är aldrig sidans.** Tab, Alt, Meta och F-tangenterna bes det aldrig om: med Tab hade
  webbläsaren i Windows tagit Alt+Tab.
- **Var fingret trycker** får en sida veta bara när dess manifest ber om det (`taps`), och bara för ett kort tryck utanför
  knapparna. Det är detsamma som ett klick utan lås redan säger.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Den första beröringen är inget tryck för ljud, och en dold sida får den inte | `spec_l_33_3_a_drawn_pad_needs_no_button` i vy-runtime |
| Inget läge före en knapp eller en beröring, vila efter att sidan dolts, inget lås av en knapp | `W6: a live page is told of a gamepad …` i `granskning.mjs` |
| Den riktiga: standardlayouten, vilan, stegen, vems den är och från när | `pad.mjs` |
| Den ritade: nere bara med ett finger på, RB med nästa knapp, ett drag är inget klick | `pad.mjs` |
| Bara knappar som finns och högst tio tecken, och en som inte ritas går inte att trycka | `spec_8_1_2_optional_fields` i vy-manifest och `pad.mjs` |
| Prövningen före låset | `granskning 0144, fynd 5` i `granskning.mjs` |
| Koden och frågan syns hela i smala fönster | `served.mjs`, 360 till 844 px |
| Samma ställe tryckt igen är inget ja | `granskning.mjs` (reglerna) och `served.mjs` (fingrar) |
| Hörnets knapp överst, också över koden under låset | `served.mjs` |
| En mus efter ett finger: låset och raden | `served.mjs` |
| Ett finger som webbläsaren tar lyfter knappen | `pad.mjs` och `served.mjs` |
| Vilka tangenter webbvisningen ber om, och aldrig dem till ett annat fönster | `pad.mjs`, SPEC-7.2.15 |
| Raden, hörnet och orden om låset i helskärm, och Escape ur låset | `served.mjs` |
| Var ett tryck är: mitt i sidan om sidan inte har bett om annat | `spec_7_2_10_a_tap_is_where_the_page_asked_for_it` och `served.mjs` |

## Vad som inte är prövat

- En riktig telefon. Safari på iPhone är bara läst om, inte kört.
- Att en skärmläsare hittar hörnets knapp medan kontrollen ritas.
