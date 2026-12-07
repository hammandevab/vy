# Frysningen av ABI 1.3

Skrivet av byggagenten den 7 december 2026.

## Vad ägaren bad om

Ägaren bad den 6 december om ljud i Arena. Ljud är en ny förmåga hos en sida, alltså en ny
ABI-version: 1.3 (SPEC bilaga F). Han fick ett provbygge för Windows att lyssna på, och skrev den
7 december: "Ser ok ut ... sen vill jag att vi kör så ljudet finns i riktiga vy och inte bara
test." Det är beslutet att frysa bilagan och släppa en klient med den. I samma meddelande bad han
om att ducka med Ctrl i Arena, och om de ändringar i Vy och ABI:t som behövs för det.

En frysning går inte att ta tillbaka. Efter den får bilagan bara tillägg under nya nummer i en ny
bilaga, aldrig rättelser. Därför granskades bilagan tre gånger innan den frystes.

## Granskningen

Granskning 0051 (`docs/reviews/0051-abi-1.3-ljud.md`), skriven av en agent som inte skrev koden,
gjordes i tre omgångar. Den första fann tolv saker, fyra av dem i bilagans text. Den andra fann
att en rättning hade gjort `snd_drop` dyr utan att det debiterades, och att en mening lovade mer
än märket i adressfältet gör. Den tredje, av bilagan som den skulle frysas, fann att meningen om
tangenterna sade fel sak på två ställen. Allt är rättat, och texterna i SPEC-F.3.1 och i slutet
av SPEC-F.2.8 är granskarens egna förslag. De viktigaste ändringarna i bilagan under vägen:

- **Trycket prövas i fönstrets process**, inte bara i flikens (SPEC-F.2.9). En flikprocess som
  tagits över låter inte före ett tryck.
- **Summan av det en sida spelar blir aldrig starkare än klientens egen ljudstyrka**
  (SPEC-F.2.1), och det går att fälla med ett test. Hur stark den är står utanför bilagan.
- **Ljudens id är 1, 2, 3 ...**, och `snd_sample` ger `E_QUOTA` när de är slut (SPEC-F.2.2).
- **En spelning tar slut efter klientens klocka också där ingenting hörs**, i ljudets takt
  (SPEC-F.2.8).
- **En tangent med Ctrl är sidans medan musen är låst**, om samma tangent utan Ctrl är det
  (SPEC-F.3.1). Det kom till för att Ctrl ska kunna ducka: Ctrl+W stänger annars fliken.

## Vad som fryses

Det en sida kan bygga på: importerna `snd_sample`, `snd_drop` och `snd_play` (nummer 39–41) med
sina svar och gränser (SPEC-F.2.1–F.2.9), och regeln om tangenter med Ctrl under muslåset
(SPEC-F.3.1).

Utanför bilagan, och fritt att ändra i en senare klient: vad ett ljud kostar i bränsle
(SPEC-9.3.5), hur ljudet blandas, hur starkt det är, utgången och märkets tider (SPEC-11.3.6), och
vad som gäller för en Ctrl som hålls när låset släpps och för Meta (SPEC-11.3.7). Bilagan hänvisar
till SPEC-11.3.6, så den meningen ska finnas kvar.

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att ABI 1.3 är fryst sedan v0.6.0, och SPEC-F.1.2 gäller.
- `docs/ABI-1.3.md` är låst till sin SHA-256 (`spec_f_1_2_abi_1_3_listing_is_frozen`), som
  listningarna för 1.0, 1.1 och 1.2.
- `docs/SPEC-fryst.txt` har fjorton nya rader för bilaga F: varje mening, tabellen och hela
  delen. Inga gamla rader är ändrade.
- `an_abi_under_work_is_not_released` räknar 1.3 som fryst.
- Sajten publicerar sidor för 1.3 (`tools/publish_site.sh`), alltså Arena med ljud.
- Arbetsytans version är 0.6.0 (commiten `release: v0.6.0`, med `docs/notes/v0.6.0.md`).

## Det som inte är prövat

**Ljudet på andra datorer än ägarens.** Ägaren har lyssnat på provbygget på sin Windows-dator och
sagt att det ser ok ut. Ingen har hört det på Linux, och på Mac spelar klienten ingenting än. Allt
som kan gå fel där ligger i utgången (SPEC-11.3.6), utanför bilagan.

**Ctrl under låset med en riktig mus och ett riktigt tangentbord.** Regeln kom till samma dag som
frysningen och är prövad i huvudprocessen med en sida som loggar sina tangenter, inte av en
människa. Det som fönstret gör (vilka tangenter systemet alls lämnar till klienten) står utanför
bilagan.

**Om en flikprocess som tagits över kan nå ljudenheten genom operativsystemet.** Bilagan lovar
det inte (SPEC-F.2.9 säger bara att en sida inte har någon import som når den). Frågan hör till
den externa sandbox-granskningen (M4, öppen).

## Prestandagrinden

Mätt den 7 december på byggmaskinen, i samma session: klienten från `main` och klienten från
frysningen, var och en med sina egna sidor, i tur och ordning två gånger med 30 körningar per rad
(`vy-cli bench --compare`).

Maskinen brusar mer än grindens 5 %: samma klient skiljer sig från sig själv med mellan 0,61 och
1,62 gånger per rad mellan de två varven. I varje varv låg ett tjugotal rader över gränsen för
klienten efter, men inte samma rader, utom några kompileringsrader och rasteriseringen av tre sidor
med sprites (Hopp, Hopp med sprites och Dockor: omkring 9 ms mot 6–7,5). De raderna mättes därför
om var för sig, tre gånger i tur och ordning för varje klient:

| Rad | före (ms) | efter (ms) |
| --- | --- | --- |
| `raster.page.dockor` | 8,0 · 9,3 · 6,6 | 6,6 · 6,0 · 5,9 |
| `compile.skriv` | 112 · 103 · 115 | 104 · 118 · 103 |
| `compile.widgets` | 104 · 109 · 97 | 117 · 108 · 115 |
| `compile.gallery` | 43 · 41 · 40 | 48 · 35 · 32 |
| `first-frame.hello` | 46,5 · 42,6 · 43,6 | 45,9 · 44,3 · 43,7 |

Mätta så går klienterna inte att skilja åt. Det stämmer med vad som är ändrat: ingen rad i
rasteriseraren (`vy-render`) eller i display-listan (`vy-dl`) skiljer `main` från frysningen, och
sidorna i tabellen är byte för byte desamma i båda byggena. Ändringarna ligger i `vy-runtime`
(ljudets tre importer och deras bokföring) och i `vy-shell`. Den här maskinen kan alltså inte visa
en regression på 5 %, och inte heller utesluta en; CI:s jobb `bench` rapporterar mot sin egen
baslinje när grenen når `main`.
