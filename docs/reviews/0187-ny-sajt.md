# PR #148 – Ett nytt projekt är en egen sajt, och de senaste rättningarna i 3D-lagret

Granskat: `e045830` mot `github/osedda`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** Mappen `mall/` och `vy-dev new` ger ett projekt som en värd (Railway) kan bygga och visa utan att något
installeras. Dessutom ligger tuschlinjer nu bakom eld och glas, glesa urklipp finns kvar på håll, och fönstret mäter hur lång
tid grafikkortet tar på sig.

**Spec-id som berörs.** Ändrade: SPEC-9.3.3, 9.3.4, 11.3.3, 11.3.4, L.7.4, L.9.2, L.21.1 och L.21.2. Inget fryst är rört.

**Risk.** Att utgivarens nyckel hamnar i repot, i bilden eller i loggen, och att en sida får fönstret att stå still.

## Var kan nyckeln hamna?

| Plats | Svar |
| --- | --- |
| Bilden som körs | Nej. Bara sajten och ett program kopieras dit. Bygget signerar med en egen nyckel som slängs. |
| Loggen | Nej. En felaktig `VY_KEY` nämns bara vid namn, och bara den publika nyckeln skrivs ut. |
| Volymen | Ja, avsiktligt, och bara läsbar för programmet. |
| Byggets mellanbild hos värden | Ja, om en nyckelfil ligger i en undermapp (fynd 4). |

## Fynd

**Rättas på toppen, före nästa släppta klient**

1. **Tidsgränsen för grafikkortet går att gå runt** (`vy-render/src/layer_time.rs:26`). SPEC-11.3.4 säger att en sida inte ska
   kunna låsa fönstret för de andra. Men räkningen börjar om efter en snabb bild. Jag gav mätaren varannan tid på
   1,9 s och varannan på 5 ms, hundra gånger, och lagret ritades fortfarande. Låt en långsam bild räknas kvar tills flera snabba har gått.
2. **Provbygget säger fel när gränsen slår till** (`tools/windows_prov/`, fem `.cmd`, i `Spela Djupet.cmd` rad 41). Loggen får
   först raden "drawn by the GPU" och sedan "left out, too heavy for this GPU". Filen letar efter den första först och svarar
   "GRAFIKKORTET RITADE 3D-LAGRET". Det är just det ägaren ska prova. Leta efter "too heavy for this GPU" först.

**Rättas efter merge**

3. **`mall/` pekar på en commit som bara finns i den här PR:en, och ingen bygger `mall/`** (`mall/Cargo.toml`,
   `mall/Dockerfile:17`, `mall.yml`). När PR:en slås ihop får commiten ett nytt id på main. En sådan commit gick att hämta för
   en tidigare PR, men GitHub lovar det inte. CI bygger ett nytt projekt, inte kopian som användaren får. Kör `tools/mall.sh`
   med en commit på main, och låt `mall.yml` bygga `mall/` också.

**Kan vänta**

4. **`.dockerignore` stoppar bara nycklar i projektets rot** (`mall/.dockerignore:3`, `scaffold.rs:379`). Till skillnad från i
   `.gitignore` gäller `*.key` där inte undermappar. `docs/RAILWAY.md:50` lovar mer. Skriv `**/*.key`.
5. **Ett test är grönt fast regeln är borta** (`cut_tests.rs:394`). Jag lät urklippets kant vara densamma i alla storlekar, och
   `a_sparse_grating_does_not_vanish_far_away` höll ändå. Testet bredvid fångade felet.
6. **Starten är inte "direkt" för en stor sida** (`host.rs:172`). Sidan packas om vid varje start: 7 s för 32 MB med samma
   komprimering här, alltså omkring en halv minut för 128 MB (räknat).

**Bevis.** `spec_trace.py` ger 439 av 439. I CI är bilden, servern och storleken gröna; resten gick fortfarande när jag skrev.
Linjerna ritades som referensen på Mesa, också vid mycket låg exponering: högst 0,004 % av pixlarna avviker, och 1,5 % i ett
fall på gränsen till det tillåtna, med högst 11 av 255. Avkodarens nya gräns stänger fynd 2 i 0160. Guldbilder: elva i Däcket,
Djupet, Hamnen och Ängen, som väntat, och Arenas gamla är tillbaka.

**Nya beroenden.** Inga.

**Hotbild.** Ändrad: `vy-dev host` läser och skriver utgivarens nyckel. PR-textens hotbild stämmer, utom i fynd 4.

**Inte prövat.** Railway och ett eget bygge av bilden (ingen Docker här). Ett riktigt grafikkort. Fynd 2 och 4 är lästa, inte körda.

**Rekommendation.** Merge. Fynd 1 och 2 rättas på toppen, och fynd 3 så snart PR:en är inne.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat.** Tre långsamma lager bland en sidas 600 senaste räcker också (SPEC-11.3.4,
  `spec_11_3_4_quick_ones_between_do_not_hide_the_slow`).
- **Fynd 2: rättat** i de fem filerna.
- **Fynd 3: till hälften.** `mall.yml` bygger nu också `mall/`. Commiten den pekar på byts med `tools/mall.sh` när den finns
  på main; PR:en slås ihop så att dess commits behåller sina id.
- **Fynd 4 och 5: rättade.** **Fynd 6: kvar.**
