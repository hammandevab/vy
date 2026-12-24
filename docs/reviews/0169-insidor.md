# PR #130 – Böjda figurer ljussätts på den sida ögat ser

Granskat: `d9d77f1` mot `github/grafik-moln`, och på travens topp. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Figurerna i Däcket hade vita fläckar i kläderna, där tygets insida kom fram. Insidan får nu samma ljus som
tyget runt om, och kantljuset lyser inte på en yta som ses bakifrån.

**Spec-id som berörs.** Ny: SPEC-L.3.2. Ändrade: SPEC-L.3.1 och L.11.1. Inget fryst är rört: en vanlig `MESH` ljussätts som
förut (SPEC-D.7.4).

**Risk.** Liten. Bara utseendet ändras. Fel här syns som fläckar eller som ljus från fel håll. Sidan får ingen ny makt, och
inget kostar mer.

## Fynd

**Rättas före merge.** Inga.

**Kan vänta.** Inga nya. PR-texten säger själv att ett starkt kantljus ihop med tuschlinjer fortfarande ger vita prickar.
Däcket går runt det med ett svagare kantljus (0,2 i stället för 1,4). Skriv gärna in det i guiden för 3D-spel, så att nästa
sida slipper leta.

**Bevis.** CI är grön. Jag jämförde Däckets guldbild före och efter: fläckarna i manteln och prickarna runt figurerna är borta,
och resten är sig likt. Jag stängde av regeln på två ställen, och ett test föll båda gångerna:

- i referensen föll `spec_l_3_2_*`;
- på grafikkortets väg avvek armarna sedda inifrån med 5,2 % av pixlarna (gränsen är 0,5 %).

Specen säger att regeln också gäller i spegelbilden, och det har inget test. Jag provade: böjda figurer sedda inifrån, med
spegling, tuschlinjer, kantljus, genomsken och moln, gav högst 0,001 % avvikelse. Guldbilder: Däckets två, för att fläckarna är
borta.

**Nya beroenden.** Inga.

**Hotbild.** Oförändrad. Ingen ny ABI-import.

**Inte prövat.** Ett riktigt grafikkort.

**Rekommendation.** Merge.
