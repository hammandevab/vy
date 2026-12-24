# PR #123 – Urklipp i 3D-lagret (`dl_cut`), och Däckets vant av rep

Granskat: `fec807d` mot `github/grafik-metall`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En bild kan få hål där den är genomskinlig, så att en platta blir ett löv, ett rep eller ett staket.
Hålen finns i bilden, i linjerna och i skuggan. Däckets vant är gjorda så.

**Spec-id som berörs.** Nya: SPEC-L.20.1–L.20.5, L.21.1 och L.21.2. Ändrade: SPEC-9.3.3, L.2.3, L.14.1, L.16.1 och
L.17.1. Inget fryst är rört.

**Risk.** Liten för säkerheten: opkoden bär ett bildnummer och ett tal, och en yta med hål betalar som om den vore hel.
Risken är att urklippet ser fel ut, och att regeln sedan är fryst.

## Fynd

**Rättas före merge.** Inga.

**Avgörs innan bilaga L fryses**

1. **Ett glest urklipp försvinner på håll, men skuggan ligger kvar** (SPEC-L.21.1 och L.21.2). På håll läses en mindre
   storlek av bilden, där genomskinligheten är ett medelvärde. Skuggan läser alltid bilden i full storlek. Jag ritade ett
   galler som till en tredjedel är täckt, med kanten 0,5:

   | Gallret | Röd yta i bilden | Skugga på golvet |
   | --- | --- | --- |
   | nära | 7,5 % | 5,5 % |
   | långt bort | 0,0 % | 4,7 % |

   Koden gör som specen säger. Det vanliga sättet är att göra de mindre bilderna så att lika stor del av ytan blir kvar.
   Behålls regeln bör `m3::Cut` i SDK:t säga det, för en sida kan bara välja mellan för tjockt nära och borta på håll.

**Kan vänta**

2. **Alla sidor med 3D betalar lite för hålen** (`gl3d.rs:617` och `651`). Programmet som ritar skuggkartan var tomt och kan
   nu kasta bort pixlar, också när listan inte har något urklipp. Ett grafikkort kan rita långsammare då. Jag har inte mätt
   det. Ta med det när SPEC-13.2.1 mäts på ägarens dator.

**Bevis.** CI är grön. GL-testets tre fall är gröna (Mesa): högst 0,011 % av pixlarna avviker. Mina egna fall med urklippta
instanser, spegling och två skuggkartor i skala 0,5 till 2 gav högst 0,006 %. En lista med 131 072 urklipp nekades på 2 ms.
Guldbilder: Däckets två, för att vanten är nya.

**Nya beroenden.** Inga.

**Hotbild.** Ny ABI-import: `hotanalys-urklipp.md`. Den stämmer med koden.

**Inte prövat.** Ett riktigt grafikkort. Siffran 78 % av bränslet i PR-texten.

**Rekommendation.** Merge. Fynd 1 är ett beslut för ägaren före frysningen. Grenen saknar det sista commit:et i #122 och
har samma ändring i ett eget; de går ihop utan konflikt.

## Svar från byggaren (24 december 2026)

- **Fynd 1: avgörs före frysningen.** Regeln görs om så att lika stor del av ytan blir kvar på håll; det blir ett eget
  `spec:`-commit.
- **Fynd 2: rättat.** Det som är helt ritas i skuggkartan av ett program som inte kan kasta bort pixlar, och bara det som har
  hål av det andra. Vad det ger på ett grafikkort är omätt.
