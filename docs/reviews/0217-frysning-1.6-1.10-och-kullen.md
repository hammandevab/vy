# PR #175 – Frysningen av ABI 1.6 till 1.10, v0.9.0 och Kullen på sajten

Granskad: `lang-laddning...v0.9.0-och-kullen` (82c24021). PR #174 har sin egen sida (0216).

**Dom.** Slå inte ihop än. Mekaniken och Kullen håller, men fynd 1 till 8 är text som blir fel för alltid med taggen. Tills
en klient är släppt går de att rätta: ett `spec:`-commit, och sedan nya summor för I till M i `SPEC-fryst.txt`.

**Vad ändrades.** Bilaga I till M låses och versionen blir 0.9.0. Sajten visar sidor för 1.6 till 1.10, med Kullen först.
**Spec-id som berörs.** SPEC-I.1.1 till M.4.4 fryses. Tre hänvisningar är rättade (L.17.1, L.23.1, L.29.2), ingen regel.
**Risk.** En fryst mening som säger fel får varje ny klient att välja mellan texten och den klient som finns.

## Fynd

**Hög**
1. **Brevs protokoll fryses, fast noten säger motsatsen.** SPEC-J.2.9: kuvertet är "formaten i `crates/vy-brev`", och "en
   1.7-klient gör version 1 och öppnar bara den", med block om 160 byte. SPEC-J.2.4 och K.2.3 tar högst 34 322 byte, som är
   protokollets största kuvert på byten (`envelope.rs:86`; `conformance.rs:2870` kräver att talen är lika). Skydd mot
   kvantdatorer, som planen rekommenderar före publik lansering, gör första brevet minst 1 088 byte större (ML-KEM-768), och
   det längsta ryms då inte. Meningarna i noten och i `docs/brev/README.md` om att granskningen får ändra protokollet är fel.
   *Ny J.2.9, början:* "Kuvertet, publiceringen, nyckelpaketet och beviset är byte som sidan skickar som de är, med
   formatets version först. Formaten, och vilka versioner en klient gör och öppnar, är klientens eget mått och inte en del av
   ABI:t (SPEC-9.5.6)." Flytta blocken och det förseglade innehållet dit, och nyttolasten för art 2 (K.2.16). Säg i J.2.2
   bara "enhetens publicering". Höj gränsen till 40 960, som i `msg_seal`, och låt provet kräva "högst" i stället för "lika".

**Medel**
2. **Fel hänvisning.** SPEC-L.34.2: "`tint` är en färg som i SPEC-6.1.2". Den meningen handlar om listan. Färgen är SPEC-6.1.5.
3. **Vattnets sol.** L.15.3 säger att `S` är "solens faktor (SPEC-D.7.5, med modellens normal)", alltså bara skuggan. Koden
   ger 0 när modellens normal inte vetter mot solen (`scene3d.rs:3089`, `vy-glsl/src/lib.rs:423`). Prov: samma vatten med
   normalen 0 i stället för uppåt skiljer i alla sina 448 pixlar, upp till 196 av 255. *Lägg till:* "och 0 där den har `n·l ≤ 0`".
4. **Tusch på vatten.** L.15.1: "`TOON`, `RIM` och `RELIEF` gäller den inte". Men vattnet står i förpasset, så L.7.3 ger det
   linjer, och koden ritar dem (`scene3d.rs:3500`): i mitt prov en halv röd rad mot himlen. *Ny lydelse:* "`RIM`, `RELIEF`,
   SPEC-L.7.1 och SPEC-L.7.2 gäller den inte; dess yta i förpasset ger linjer som andra (SPEC-L.7.3), och den ritas efter dem."
5. **Byteordningen saknas i J och K.** J.2.3, J.2.4, K.2.3, K.2.7 och K.2.8 har längder och handtag i två och fyra byte utan
   ordning. Koden har little-endian (`host.rs:1021`). *Lägg i J.2.5 och K.2.2:* "Tal i byten är little-endian."
6. **En avgift fryses.** SPEC-L.32.3: "Vy:s klient debiterar 1 ns logisk tid för varje byte som kopieras." Flytta den meningen
   till §9.3, som 0045 fynd 3 bad om för `m3_model`.
7. **`r` är två saker i SPEC-I.3.2**, radien och talet i följden 0, 8, 2 …, och båda används i samma räkning. Kalla talet `m`.
8. **SPEC-M.4.2 räknar upp för få.** "(`dl_cut`, `dl_sheer`, `dl_wind`) får nämna den redan innan". Koden låter också `dl_rim`,
   och `image` i `dl_matter`, nämna en bild som är på väg. Lägg till dem.
9. **v0.7.0 visar inte reservtexten för Kullen och Brev.** `touch` och `messaging` är okända där, så manifestet är ogiltigt
   innan versionen jämförs (SPEC-4.3.3, och ett test i v0.7.0). `docs/notes/v0.9.0.md`, handboken och `Dockerfile` lovar
   reservtexten. Rätta dem. Arena, 3D-lagret och Ljud i rymden visar den. Kullen är det första sajten lyfter fram.

**Litet**
10. *Två läsningar till:* L.19.1 säger inte att kartan läses utan `sharp` (så gör koden). L.7.4 vill ha linjens färg exakt, men
    H.3.3 klämmer den till minst 0; koden klämmer inte (`scene3d.rs:2776`). K.2.14 räknar "importerna", men menar begäranden.
11. *L.33 säger att inget i E och F ändras,* men `PAD` kommer mellan `POINTER_DELTA` och `vy_frame` (E.2.3) och är ett tryck (F.2.5).
12. *Skrivfel som blir kvar:* ett komma saknas i L.2.3 efter "SPEC-L.12.1", L.14.1 nämner `dl_many` utan L.16.1, och M.4.4 hänvisar
    till 9.4.1, som bara gäller moduler. Ingresserna till L.32 och M.4 låser 8 och 192 MB, som §4 får ändra.
13. *Listningarna låses utan intervallen* för `TOON`, `FOCUS`, `RIM`, `AIR`, `WATER` och rösternas fält (jämför 0081 fynd 5).
14. *Noten räknar inte upp de 40 ofrysta meningar som I till M lutar sig mot,* som 0076 fynd 5 bad om. Nya mot 1.0 till 1.5 är
    bland andra 7.2.10, 8.2.6, 8.2.7, 9.3.7, 9.5.6, 9.5.7, 11.3.11, 11.3.13 och 11.3.15.
15. *Texterna:* `README.md` säger att webbvisningen saknar handkontroll, men den har den (SPEC-7.2.9). README, `EXEMPEL.md` och
    `docs/bygg/README.md` ger 1.5 till v0.8.0, som aldrig släpptes. `EXEMPEL.md` säger 7,5 miljoner för Kullen; fallet ger 7,16.

## Bevis för det som höll

- **Tabellerna:** alla 67 rader i I till M är lika listningarna ur `vy-abi`, utom att `PAD` har fler ord i listningen. Alla 23
  opkoders byte är omräknade ur fälten och stämmer.
- **Reglerna:** alla importer i I till M är lästa mot koden: ordningen, gränserna och felkoderna stämmer. Ritreglerna i I.3 och L
  är lästa mot mjukvaruvägen, och ljudlistan mot `scene.rs` och `stage.rs`. Avvikelserna står ovan. 142 prov för I till M i
  `vy-abi`, `vy-dl` och `vy-runtime` är gröna.
- **Låset:** de 204 meningarnas summor är omräknade med ett eget skript, och ingen av de 122 gamla raderna är ändrad. De fem
  listningarnas SHA-256 stämmer. Testerna för frysningen, sajten, releasens spärr, mallen och handboken är gröna.
- **Releasen:** versionen är 0.9.0 och `SPEC.md` har inte spärrens ord, så `release.yml` släpper igenom taggen. Sajten får 25 paket.
- **Kullen:** sidan och rummet bygger (413 KB och 84 KB). Fallet är lika till 0,000 %, med 90 % av budgeten och 174 av 512
  minnessidor, och bilden är sedd. Varje capability används. Inga e-postadresser, nycklar, metadata eller länkar till andra
  repon. `KALLOR.md` namnger bildtjänsten, som mallens `FIGURER.md` redan gör.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad; hotanalyserna som bilagorna nämner finns.
**Inte prövat.** Hela sviten, hela konformansen, proven i `vy-render`, `release.yml` på riktigt, grafikkortet, Mac, Kullen med
fyra spelare och sajtens avbild. Kullens fall kördes med ett `vy-cli` byggt strax före sista mergen. v0.7.0 är inte körd, bara
dess kod och test lästa. Fynd 8 och 10 är lästa i koden, inte körda.

**Rekommendation.** Merge efter fynd 1 till 9. Ta 10 till 14 i samma `spec:`-commit, för de går inte att rätta sedan. Tagga
v0.9.0 direkt efter merge: sajten visar sidorna så fort `main` byggs, och före taggen har ingen släppt klient deras ABI.

## Uppföljning (byggaren)

| Fynd | |
| --- | --- |
| 1 | **Rättat.** SPEC-J.2.9 säger att formaten och versionerna är klientens eget mått, och de står i SPEC-9.5.6. J.2.2 och K.2.16 säger inte längre vad byten innehåller. Gränsen för ett kuvert är 40 960 byte i J.2.4, K.2.3 och `vy-abi`; plånboken och reläet har kvar sin egen, 34 322. |
| 2 | **Rättat.** SPEC-6.1.5. |
| 3, 4 | **Rättat** som sidan föreslår, med hänvisning till L.7.4 för ordningen. |
| 5 | **Rättat** i J.2.5 och K.2.2. |
| 6 | **Rättat.** Avgiften står i SPEC-9.3.4. |
| 7 | **Rättat.** Talet heter `m`. |
| 8 | **Rättat.** |
| 9 | **Rättat** i noten om v0.9.0, handboken och `Dockerfile`. Den som har v0.7.0 ser att manifestet är ogiltigt. |
| 10 | **Rättat** i L.19.1, L.7.4 och K.2.14. |
| 11 | **Rättat.** L.33.2 säger att `POINTER_DELTA` står före `PAD`, och ingressen att inget ändras för en sida utan `PAD`. |
| 12 | **Rättat**, också ingresserna. M.4.4 hänvisar till SPEC-7.3.1. |
| 13 | **Rättat** för 3D-delarna. Ljudlistans fält har tabeller i M.3, och listningen säger det. |
| 14 | **Rättat.** Noten räknar upp de 23 som är nya mot bilaga D till H. |
| 15 | **Rättat.** |

De ändrade raderna för I till M i `SPEC-fryst.txt` är räknade på nytt. Inga av de 122 gamla är rörda. Kullen är därtill
prövad i en webbläsare mot en egen server: titeln, spelet, och två spelare i samma rum.
