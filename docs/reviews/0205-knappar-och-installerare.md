# Granskning 0205 – Knapparna på telefonen, märket och en installerare för Windows

Granskat: PR #163, grenen `telefon-och-installerare` vid `ac6debb`, och rättningen `242623d`. Jag skrev inte koden.

**Vad ändrades.** Manifestet kan säga vilka knappar webbvisningen ritar på en pekskärm och vad som står på dem (`touch`).
VyberWeb har en ikon och en installerare för Windows, som också gör att `vy://`-länkar öppnas i programmet.

**Spec-id som berörs.** Ändrade: SPEC-7.2.10 och SPEC-8.1.2. Inget fryst rörs.

**Risk.** Den som drabbas är användaren på en telefon, om en sida kan skriva så att det ser ut som webbvisningen själv, och den som
trycker på en `vy://`-länk från någon annan.

**Svaret på huvudfrågan.** En länk utifrån kan bara öppna en adress: ingen fil, ingen flagga, inget andra ord. Installeraren rör
bara användarens egen mapp och tar bort allt den lade dit. Texten på knapparna håller sig däremot inte inom dem.

## Fynd

**Måttligt**

1. **Sidans text går utanför knappen** (`webb.css:202`, `signSize` i `vy-webb.mjs:1442`). Texten blir aldrig mindre än 9 px och klipps
   inte. Uppmätt i Chrome med grenens stilmall, på de små knapparna (29 px): "Mycket län" blir 48 px och tio W blir 95 px.
   Orden lägger sig över knapparna bredvid. En sida kan alltså få fram längre text i ett lager där den inte ska
   kunna rita, och hotanalysen säger på rad 70 att den inte kan skriva utanför dem. Raden ovanför når den inte.
   *Förslag:* `overflow: hidden` på `.key`, och ett prov som mäter tio breda tecken. Kortare gräns för de små knapparna vore bättre.

**Ringa**

2. **Tecken som vänder eller staplar text godtas** (`validate.rs:881`). Bara styrtecken stoppas, inte till exempel U+202E eller
   kombinerande tecken. Läst, inte sett i en webbläsare. *Förslag:* neka dem i samma regel.
3. **Den som laddar ner kan inte kontrollera filen** (`windows-prov.yml`). Installeraren är inte signerad, och sajten ska be folk trycka
   sig förbi Windows varning. *Förslag:* skriv filens SHA-256 i texten till provbygget tills den är signerad. Texten där
   nämner inte heller installeraren än, bara zip-filen.
4. **Fel filnamn i en kommentar** (`VyberWeb.nsi:8`). Provet ligger i `windows-prov.yml`, inte i `installerare.yml`.

**Rättat under granskningen**

5. **Ett test var rött vid `ac6debb`.** `the_windows_test_build_is_published_as_a_pre_release_with_no_key` räknade med två jobb, och nu är
   de fyra. `242623d` rättar det. Testet är grönt hos mig på `bygg-lank`, som har samma commit.

## Det som stämmer

- **`--open`.** Ett enda ord som börjar med `vy://`, högst 2 048 tecken och bara skrivbara ASCII-tecken. Ett citattecken i länken ger
  två ord, och då öppnas ingenting av den. `--tab` och `--screenshot` går inte att nå den vägen (läst, och testet täcker det).
- **Installeraren på riktig Windows**, i CI vid `ac6debb`: installerad utan administratör, länken på plats, nej medan programmet körs,
  en ny version ovanpå, och efter borttagningen finns varken mapp, genväg, länk eller rad under appar kvar.
- **Borttagningen** tar bara sina egna filer och tar bara bort `vy://` om länken fortfarande går till det här programmet. Den säger att
  Vy-ID och det sparade ligger kvar.
- **Inget läggs ut** från main förrän installeraren har körts på Windows.
- **`touch`** prövas i manifestet: bara knappar som finns, högst tio tecken, från ABI 1.9. En knapp som inte ritas går inte att trycka.
  Texten sätts som text, aldrig som HTML. SDK.md säger att en äldre klient nekar en sida som har fältet.

**Bevis.** `pad.mjs` ger 16 av 16, `spec_trace.py` 464 av 464 och testerna i `vy-manifest` är gröna. Inga guldbilder ändrades.

**Nya beroenden.** Inga i programmet. Installeraren byggs med NSIS ur Ubuntus paket.

**Hotbild.** `hotanalys-pekskarm.md` är uppdaterad. En mening där stämmer inte (fynd 1).

**Inte prövat.** En riktig telefon, och installerarens fönster för hand. `vy-shell` har jag läst men inte byggt. CI var inte klart på
`242623d` när jag skrev det här.

**Rekommendation.** Merge efter fynd 1, som är en rad i stilmallen och ett prov, när CI är grönt. Resten kan vänta.
