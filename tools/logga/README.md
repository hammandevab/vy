# Märket

Ett V som är två öppna sidor, och en sol som går upp mellan dem. "Vy" är det man ser.

`python3 tools/logga/gor.py` ritar allt i `assets/logga/`: `vy.svg` (sajten), `vy-512.png` (där en bild
behövs), `vy.ico` och `vy.res` (programmet och installeraren) och installerarens två bilder. Ändra i skriptet och
kör det; ändra aldrig filerna för hand. Kör det också när versionen i `Cargo.toml` byts: `vy.res` har den i sig,
och `the_windows_resources_are_of_this_version` i `vy-shell` säger till.

| | |
| --- | --- |
| Djupgrön | `#123c2c` |
| Grön (sajtens accent) | `#1f5f45` |
| Ljusgrön | `#cfe0d2` |
| Papper | `#f6efdf` |
| Sol | `#f2b441` |

Installeraren (`tools/installera/VyberWeb.nsi`) byggs och provas av `.github/workflows/windows-prov.yml`.
