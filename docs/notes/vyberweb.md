# VyberWeb: klientens namn

Ägaren döpte klienten till **VyberWeb** den 16 december 2026. Formatet heter fortfarande Vy: en sida
är en Vy-sida, adresserna är `vy://`, kontot är ett Vy-ID och specen är Vys.

Det användaren ser har bytt namn:
- fönstrets titel ("Arena – VyberWeb", och "VyberWeb" utan sida);
- rubriken på en tom flik;
- namnet som skärmläsaren får (`toolkit_name`);
- klientens egna texter om sig själv ("Sidan är gjord för en nyare version av VyberWeb");
- rubriken när en sida kräver en nyare klient ("Sidan kräver en nyare version", kort nog för en rad
  också i det smalaste fönstret, granskning 0114 fynd 3);
- klientens rad i devtools ("klient: VyberWeb 0.x");
- namnet på flikprocessernas AppContainer-profil i Windows. Profilen görs bara med
  `VY_SANDBOX=strict`, en gång, och en dator som redan har den behåller namnet "Vy tab process".

I Windows-provbygget:
- programmet heter `VyberWeb.exe` och mappen `VyberWeb`;
- zip-filen heter `VyberWeb-Windows-provbygge.zip`, och samma fil läggs också upp under det gamla
  namnet `Vy-Windows-provbygge.zip`, så att en gammal länk ger dagens bygge;
- startfilerna och `Instruktioner.txt` säger VyberWeb där de menar programmet, och
  arbetsflödet letar efter startfilernas nya rader (granskning 0114 fynd 1 och 2).

Inte ändrat än:
- craten heter `vy-shell`, och loggraderna börjar med `vy-shell:`; startfilerna söker efter dem;
- release-arbetsflödets zip-filer (`vy-<version>-<mål>.zip`) och programmet i dem;
- domänen: sajten flyttar till vyber.se när ägaren har lagt in den hos Railway och Simply.

Frågan om Brev i klientens rad säger "Nycklarna stannar här": med "i VyberWeb" fick meningen inte
plats för lika långa namn som förut (granskning 0114, fynd 4).

Specen är oförändrad. Sju normativa meningar (SPEC-11.3.5, 11.3.6 och 11.3.8–11.3.12) talar om
"Vy:s fönster", alltså klientens. De ligger utanför de frysta delarna; att byta ord där är ett eget
`spec:`-commit.

Inte heller ändrat: macOS-appen heter `Vy.app` och syns som Vy i menyraden och Dock, och sidorna
Arena och Brev säger "Vy frågar" om klienten i sina egna texter (det kräver nya guldbilder).
