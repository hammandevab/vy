# Färre sidor

**Vad.** Elva äldre exempelsidor är borta: Tavlan, Kalkylark, Ritbord, Rymd, Dockor, Hopp med sprites, Tassar, Däcket,
Djupet, Hamnen och Ängen. Med dem gick 79 konformansfall, deras bilder och träd, sju startfiler i provbygget för
Windows och de prov som bara handlade om sidorna. Omkring 51 000 rader.

**Varför.** Ägaren vill att det som utvecklas är Arena, Brev och Kullen, och att gammal utvecklingslogik inte följer med.
Kullen är det exempel en utomstående börjar från, och guiden till ett 3D-spel pekar nu bara dit.

**Vad som är kvar, och varför.** Referenssidorna, `widgets`, `sprites`, `intyg` och `ljud` är provet av de frysta delarna
av formatet. Proven av lagringen körs mot `skriv` och `block`. `hopp` och `hopp3d`
bär proven av webbvisningen, av Mac-appen och av 3D-lagrets facit; de går när den äldre 3D-ritningen gör det.

**Det som flyttade.** Kullens två figurer, deras bilder och gnistan ligger nu i `modules/kulle/res` med samma namn som i
projektet som `vy-dev new --game` skriver, så att mallen är Kullen fil för fil. Fyra modeller som bara proven av SDK:t och
importen läser ligger i `conformance/figurer`.

**Ny:** `modules/lagret`, referenssida 16. De nio delar av 3D-lagret som bara de borttagna sidorna ritade (skärpa,
kantljus, dis i höjdled, ytor, spegel, genomlyst duk, vind, molnskugga och vatten) finns där i en och samma lista, så att
sviten fortfarande fäller en klient som saknar någon av dem (granskning 0213, fynd 2).

**På den publika sajten** försvinner sju sidor med nästa utläggning: Tavlan, Kalkylark, Ritbord, Rymd, Dockor, Hopp med
sprites och Tassar. De fyra andra låg aldrig där. En länk till en av dem ger 404, och "Spela Tassar via servern.cmd" i ett
äldre provbygge öppnar inget. Det någon har sparat i Tavlan, Kalkylark eller Ritbord, och topplistan i Hopp med sprites,
ligger kvar på den datorn men har ingen sida som visar det. Ägaren vet och kan lägga tillbaka dem ur historien.

Sista commit med sidorna: `5d83a6fe`.
