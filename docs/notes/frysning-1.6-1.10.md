# Frysningen av ABI 1.6, 1.7, 1.8, 1.9 och 1.10

Skrivet av byggagenten den 30 december 2026.

## Vad ägaren bad om

Den 30 december frågade byggagenten om det var dags att låsa det som byggts sedan ABI 1.5 och göra version 0.9.
Ägaren svarade "sen kör på med 0.9". Det är beslutet att släppa en klient med 1.6 till 1.10, och en release fryser
bilagorna (SPEC-I.1.2, J.1.2, K.1.2, L.1.2 och M.1.2).

En frysning går inte att ta tillbaka. Efter den får en bilaga bara tillägg under nya nummer i en ny bilaga,
aldrig rättelser. Bilagorna blir frysta på riktigt med den första klient som släpps med dem, v0.9.0.

## Vad som fryses

| ABI | Bilaga | Det en sida kan bygga på |
| --- | --- | --- |
| 1.6 | I | hur ljuset faller i 3D-lagret: skugga i vrår, mjuka skuggor, skarpa bilder på långt håll, solstrålar, relief och bildens färg |
| 1.7 | J | Brev: kuvert mellan två Vy-ID, förseglade och öppnade av klienten |
| 1.8 | K | förseglad text: brevets text som ett handtag, som klienten ritar och sidan aldrig ser |
| 1.9 | L | figurer med hud och leder, många av samma sak i en ritning, gnistor och spår, tecknat ljus, material, vatten och spegel, urklipp, vind, moln, skuggor långt bort, genomlyst löv, filtrerade bilder i 2D och handkontroll |
| 1.10 | M | ljudlistan: ljud ur paketet med plats, väggar, rum och musik i lager |

Med dem följer importernas och opkodernas nummer, deras byte, gränserna, felkoderna och ordningen i 3D-delen.

Utanför bilagorna, och fritt att ändra i en senare klient: vad något kostar (SPEC-9.3.3, SPEC-9.3.4, SPEC-9.3.5), hur
nära grafikkortet ska komma referensen (SPEC-11.3.3), hur klienten frågar användaren, och **hur ett brev förseglas
på vägen**. Formaten i `crates/vy-brev`, och vilken version en klient gör och öppnar, står i SPEC-9.5.6. Protokollet ska
granskas av någon utanför projektet före en publik lansering (`docs/brev/README.md`, beslut 4), och frysningen hindrar
inte att granskningen ändrar det. Så var det inte skrivet från början: granskning 0217 fann att bilaga J låste version 1,
och att gränsen för ett kuvert var just dagens längsta. Ett skydd mot kvantdatorer gör det första brevet drygt en
kilobyte längre, så gränsen är nu 40 960 byte.

Bilagorna lutar sig mot meningar utanför de frysta delarna. De får ändras men ska finnas kvar och handla om samma sak.
Utöver dem som bilaga D till H redan nämner är de SPEC-4.1.4, 4.1.5, 6.1.5, 6.4.2, 6.4.3, 7.2.1, 7.2.10, 7.3.1, 7.4.8,
8.1.2, 8.2.6, 8.2.7, 9.3.7, 9.5.6, 9.5.7, 10.2.1, 10.2.2, 10.2.3, 10.3.3, 11.3.2, 11.3.11, 11.3.13 och 11.3.15.

## Granskningen

Varje del av bilagorna granskades när den byggdes, av en agent som inte skrev koden (sidorna i `docs/reviews/`
från 0082). Hur de skulle frysas granskades i 0217.

## Vad frysningen ändrade

- Statusraden i `SPEC.md` säger att de fem är frysta sedan v0.9.0 (ett eget `spec:`-commit). Tre meningar,
  SPEC-L.17.1, L.23.1 och L.29.2, skrev avsnitten D.7 och L.21 som om de vore meningar med de numren. De säger nu
  "D.7" och "L.21". Ingen regel är ändrad.
- `docs/ABI-1.6.md` till `docs/ABI-1.10.md` är låsta till sina SHA-256 (`the_listings_of_v0_9_0_are_frozen`).
- `docs/SPEC-fryst.txt` har 214 nya rader: varje mening, tabellerna och varje bilaga i sin helhet. Inga gamla rader är
  ändrade. Testet som håller filen räknar nu tretton delar och 336 rader.
- `an_abi_under_work_is_not_released` räknar 1.10 som fryst.
- Sajten publicerar sidor för 1.6 till 1.10 (`tools/publish_site.sh`): Arena, Brev, 3D-lagret, Ljud i rymden och Kullen.
  Den publika serverns avbild namnger inte längre någon sida före sin release (`Dockerfile`), och reservtexterna säger
  inte längre att ingen klient är släppt.
- Bygghandboken har allt som är låst i båda utgåvorna, också registret över 3D-lagret och guiden till ett helt spel.
  Den nyaste utgåvan har dessutom vägen med en egen sajt.
- Projektmallen, `docs/SDK.md` och de andra guiderna säger från vilken version varje del finns.

`CLAUDE.md` är ägarens. Den säger ännu ingenting om 1.6 till 1.10.

## Det granskningen ändrade före låsningen

I ett eget `spec:`-commit efter granskning 0217: Brevs format flyttade till SPEC-9.5.6 och gränsen för ett kuvert höjdes
(J.2.2, J.2.4, J.2.9, K.2.3, K.2.16). Byteordningen står i J.2.5 och K.2.2. Meningarna om vattnets sol och linjer (L.15.1,
L.15.3), skuggan i vrår (I.3.2), linjernas färg (L.7.4), materialkartan (L.19.1), handkontrollens plats (L.33.2) och bilder på
väg (M.4.2) säger nu det koden gör. En avgift flyttade till SPEC-9.3.4, och några hänvisningar rättades.

## Det som inte är gjort

- Taggen v0.9.0, som görs när grenen är sammanslagen och är det som gör frysningen sann.
- Den externa granskningen av Brevs protokoll.
