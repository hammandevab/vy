# Hotanalys: handkontroll (ABI 1.9, händelsen `PAD`)

Bilaga L.33. En ny händelse, `PAD` (nr 13). Ingen ny import och ingen ny opkod.

## Vad

Klienten läser den handkontroll som användaren har anslutit och ger sidan dess läge: fjorton knappar,
två spakar och två avtryckare, högst en gång per frame. Sidan kan inte fråga efter en kontroll, inte
få den att vibrera och inte skriva något till den.

## Vem kan missbruka

- **En sida som vill känna igen användaren.** Att en handkontroll finns, vilken modell det är och hur
  många som är anslutna säger något om datorn. En spak som är sliten vilar inte exakt i mitten, och
  det värdet kan vara eget för just den kontrollen.
- **En sida som lyssnar när den inte ska.** En sida i en annan flik, eller i ett fönster bakom ett
  annat program, skulle kunna följa vad användaren gör i ett spel.
- **En sida som vill låna trycket.** Ett tryck på en tangent eller en musknapp öppnar dörrar: urklipp,
  muslåsning, identitet. Ett knapptryck på en handkontroll skulle kunna göra detsamma utan att
  användaren tänker på det som ett ja.
- **En trasig eller elak kontroll.** En USB-enhet kan skicka vad som helst, hur ofta som helst.
- **Klienten själv.** Att leta efter kontroller kostar tid, och på vissa system är det långsamt.

## Hur begränsas det

- **Inget förrän en knapp trycks ned** medan sidan visas och fönstret har fokus (SPEC-L.33.3), och
  bara läget: ingen modell, inget namn, inget antal. Klienten räknar vägen närmast mitten som vila
  (SPEC-L.33.6), så en sliten spak ger 0 och inte sitt eget värde. Resten av vägen ges i 127 steg, så
  att hur långt just den här spaken når åt varje håll inte heller går att läsa.
- **Bara sidan man spelar.** När sidan göms eller fönstret förlorar fokus nollas läget, och nästa
  gång krävs ett nytt knapptryck (SPEC-L.33.4).
- **Trycket räknas bara för ljud** (SPEC-L.33.5). Ljud kräver ett tryck så att sidor inte låter
  oombedda, och den som trycker på en kontroll medan sidan visas har bett om det. Urklipp, muslåsning,
  identitet och Brev prövar ett eget tryck på mus eller tangentbord, som förut.
- **Högst en händelse per frame** (SPEC-L.33.2), hur ofta kontrollen än skickar. Värden är fyra tal
  som skärs till sina gränser innan de når sidan.
- **Klienten letar i en egen tråd**, och bara medan en sida med ABI 1.9 visas i ett fönster med fokus.
  Tabbens process får läget genom samma väg som tangenterna och öppnar ingen enhet själv.
- **Ingen capability** (princip 4): händelsen är indata som användaren själv ger sidan med handen, som
  en tangent. Den ger ingen väg ut.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Bitarna, spakarna och avtryckarna ligger som tabellen säger | `spec_l_33_1_*` i vy-abi och vy-sdk |
| Högst en per frame, bara vid en ändring, sist före `vy_frame` | `spec_l_33_2_*` i vy-runtime |
| Ingenting före den första knappen, och ingenting av en spak | `spec_l_33_3_*` i vy-runtime |
| Nollad när sidan göms, och en äldre sida får ingenting | `spec_l_33_4_*` i vy-runtime |
| Trycket låser ingen mus och signerar ingenting, men låter | `spec_l_33_5_*` i vy-runtime |
| Fönstrets fokus, flikbytet och vilan i spakens mitt | `spec_l_33_*` i vy-shell |
