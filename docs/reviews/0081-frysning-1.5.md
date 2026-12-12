# Frysningen av ABI 1.5 (bilaga H, ljus och glas) – granskning före

Granskad: bilaga H som den står på `main` (`5f238ec`), före commiten som fryser den, mot koden i
vy-abi, vy-dl, vy-runtime (`host.rs`), vy-render (`scene3d.rs`, `gl3d.rs`), vy-sdk och listningen
`docs/ABI-1.5.md`. Jag skrev inte bilagan och har inte ändrat i den eller i koden. Mina tester ligger
i `crates/vy-render/src/review_0081.rs` (två rader i `lib.rs` tar in den): fyra stycken, alla gröna,
och de visar läget som det är.

**Dom.** Frys efter fynd 1. Bilagan är i gott skick. Varje byte, varje gräns och varje felkod stämmer
med koden, och referensen ritar det texten säger. Det räknar jag fram direkt ur meningarna. Men en
mening går att läsa på två sätt som ger olika bilder, och efter frysningen går den inte att rätta:

- **Bör före frysningen:** himlens spegling i H.3.3. Meningen säger inte att den bara gäller med
  `LOOK`, och inte heller om den läggs till före eller efter dimman. Koden gör det med `LOOK` och
  före dimman. En annan klient som läser åt andra hållet ger 26 där vi ger 0 (fynd 1).
- **Liten, bilagans text:** i H.3.5 står `x` utan att vara definierad, och i H.3.4 heter storlek 0
  aldrig storlek 0 (fynd 2). Det tas i samma `spec:`-commit som fynd 1.
- **Liten, ditt beslut:** H.2.1 räknar upp vilka opkoder som får stå före en `GLASS`. En senare
  minor-version kan då bara lägga nya opkoder i 3D-delen efter alla `GLASS` (fynd 3).
- **Liten, utanför bilagan:** grafikkortet håller glöden under 65 504, och referensen gör det inte
  (fynd 4). Listningen saknar `reach` (fynd 5). Båda går att rätta efter frysningen, men listningen
  låses då till sin SHA-256.

**Vad ändras.** Ingenting av mig. Frysningen gör SPEC-H.1.1–H.3.5 orubbliga. Efter den kan bara en ny
bilaga lägga till.

**Spec-id som berörs.** SPEC-H.3.3 (fynd 1), H.3.4 och H.3.5 (fynd 2), H.2.1 (fynd 3). Utanför
bilagan: SPEC-11.3.3 (fynd 4).

**Risk.** Fynd 1 kan bara rättas före frysningen. Efter den står meningen kvar, och två klienter som
båda följer den kan rita en blank yta i dimma olika. Det syns i Arena, som har dimma och blanka ytor.

**Bevis.**

- Gröna: vy-render `--release --lib` 126 (122 och mina 4), 1 ignorerat sedan tidigare. vy-dl 24,
  vy-abi 40, vy-runtime 121.
- `spec_trace.py`: 232 av 232. `rustfmt --check` och `clippy -p vy-render --tests -D warnings` är
  rena.
- GL-testet och konformansen har jag inte kört (se nedan). Arenas 48 guldbilder i linjärt ljus täcker
  bilaga H i pixeldiffgrinden sedan granskning 0079.

**Nya beroenden.** Inga. **Hotbild.** Oförändrad. Men punkt 4 i `hotanalys-ljus-och-glas.md` stämmer
inte helt för grafikkortet (fynd 4).

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| H.2 mot koden | Stämmer. `LOOK` 17, `LIGHT` 29, `GLASS` 76 byte. Fälten kommer i tabellens ordning, little-endian (`vy-dl`, `vy-abi`). Importerna läser 16, 28 och 76 byte och prövar i bilagans ordning (`host.rs`): tillståndet, plats och 16 ljus, byten och modellen, bilden (`E_RESOURCE`) och värdena. En `GLASS` räknas mot `MESH`-gränserna (`room_for_model`). Okända bitar i `flags` ger `E_ARG`, och hos den som ritar ritas glaset inte. |
| Ogiltigt i listan (H.2.6) | Stämmer med `scene3d::layer`. Fel ordning, för många, eller ett fel värde i `LOOK` eller `LIGHT` ger inget lager. Ett felaktigt glas hoppas bara över. Avkodaren prövar inga värden, så listans 2D-del ritas ändå. |
| H.3 mot referensen | H.3.1 stämmer på en nivå när i varje pixel, med och utan `LOOK`, också blänket. H.3.3:s spegling stämmer på samma sätt, och H.3.5 i 200 000 värden. Det visar mina tester, som räknar ur meningarna i `f64`. H.3.2 visar byggarens test med exakta värden, och H.3.4 visar `review_0078_the_glow_is_the_sentence`. sRGB räknas per punkt i varje storlek före filtreringen. Ett prov kläms till 65 504 efter varje lager. Avrundningen är `⌊c · 255 + ½⌋` utan `LOOK` och sist i kurvan med `LOOK`. |
| Grafikkortet | Samma formler i `FRAGMENT`, `DOWN`, `BLUR` och `COMPOSITE`. Storlekarna är `⌈W / 2⌉`, och raderna räknas uppifrån. Glaset skriver inget djup och ritas förmultiplicerat. Undantaget är fynd 4. |
| Det som inte går att utvidga | 16 ljus, bit 3–7 i glasets `flags` och de fyra talen i `LOOK` är stängda, som `MESH` i bilaga D. En senare version får lägga till genom nya importer, och det är projektets regel (anmärkningen under SPEC-4.3.4). Det enda som stänger mer än det behöver är ordningsregeln (fynd 3). |
| Klientens egna mått i bilagan | Inga. Kostnaden står i SPEC-9.3.3 och 9.3.4. Toleransen står i 11.3.3, och att `LOOK` behöver grafikkort står i 11.3.4. 65 504 är en regel för bilden, inte ett mått på arbetet. Det går att hålla på varje kort genom att klämma i shadern. |
| Hänvisningar ut ur bilagan | Utöver frysta meningar hänvisar H till SPEC-6.1.6, 6.5.1, 9.3.2, 9.3.3 och 11.3.3. Ingen av dem fryses. Frysningstestet ser till att de finns, men inte att de handlar om samma sak. Räkna upp dem i CLAUDE.md och i noten, som 0076 fynd 5 bad om för 1.4. |
| Mot bilaga D | D är orörd. H tar bort D.7.3:s sista mening (ingen sRGB) och D.7.6:s 0–1 bara för en lista med `LOOK`, och säger det. Glasets bit 1 betyder `adderande`, där `MESH`:s bit 1 betyder `kastar skugga`. Referensen maskar biten, så glas kastar aldrig skugga. |
| SDK och listningen | `m3::Look`, `Light` och `Glass` skriver byten i bilagans ordning, och `Frame::look/light/glass` säger rätt ordning. Listningen stämmer med `vy-abi` men saknar en gräns (fynd 5). |
| `spec_trace` | 232 av 232, och varje H-id har ett test som prövar meningen. H.3.1, H.3.3 och H.3.5 prövades bara ungefär (inom ett spann, större än, växande). Mina tester prövar dem exakt. |

## Fynd

**1 (bör före frysningen). Himlens spegling: bara med `LOOK`, och före dimman?** I SPEC-H.3.3 står:
"Varje `MESH` och `GLASS` som inte är `olyst` får därtill himlens spegling, `gloss · F · (…)`".

- Meningen säger inte att speglingen kräver `LOOK`. Meningarna före den säger "då" (med `LOOK`), men
  den här gör det inte. Ljusen i H.3.1 gäller också utan `LOOK`. En lista med `LIGHT` eller `GLASS`
  men utan `LOOK` kan därför läsas som att den speglar himlen.
- Meningen säger inte heller var speglingen läggs till. H.3.1 säger "till färgen i SPEC-D.7.4
  läggs", och då kommer dimman i D.7.6 efter. Här står bara "därtill".
- Koden lägger speglingen till färgen före dimman, och bara med `LOOK`. Det gäller både referensen
  och grafikkortet.
- Följden: en blank, svart vägg under vit himmel ger 26. Läggs den i svart dimma (t = 1) ger
  referensen 0. Med speglingen efter dimman blir det 26. Utan `LOOK` ger referensen 0, och med
  speglingen blir det större än 0.
- H.3.2:s `c` för glas ("färgen som SPEC-D.7.3 till SPEC-D.7.6 och SPEC-H.3.1 ger") tar då också med
  speglingen utan att säga det.
- Rättning som håller koden: "Varje `MESH` och `GLASS` som inte är `olyst` får då också himlens
  spegling, som läggs till färgen i SPEC-D.7.4 före dimman, som ljusen i SPEC-H.3.1: `gloss · F ·
  (sky · (½ + ½·r.y) + ground · (½ − ½·r.y))`, med …". Skriv på samma sätt "Dimmans färg
  (SPEC-D.7.6) i en pixel är då `fog + sun · haze · max(0, −v·l)^8`".
- Grönt test som visar läget: `review_0081_the_sky_shines_only_with_a_look_and_before_the_fog`.

**2 (liten, bilagans text). En bokstav för lite i två formler.**

- SPEC-H.3.5: "varje kanal av `Q` blir `y = clamp(x·(2,51·x + 0,03) / …)`". `x` står inte för något
  i meningen. I H.3.4, strax före, är `x` pixelns kolumn och `y` dess rad. Skriv: "varje kanal `q` av
  `Q` blir `y = clamp(q·(2,51·q + 0,03) / (q·(2,43·q + 0,59) + 0,14), 0, 1)`".
- SPEC-H.3.4: storlek 1 görs av "storlek `k − 1`", alltså storlek 0, men `B0` kallas aldrig storlek
  0. Skriv: "Glöden: av `P` görs storlek 0, `B0 = max(0, P − bloom_from)` per kanal, och storlek 1
  till 5, där storlek `k` har bredden …".
- Koden gör redan så, så inget test behövs.

**3 (liten, ditt beslut). Ordningsregeln stänger 3D-delen bakom `GLASS`.** SPEC-H.2.1 räknar upp vad
som får stå sist före `dl_glass`: "`SCENE`, `MESH`, `LOOK`, `LIGHT` eller `GLASS`".

- Lägger 1.6 till en opkod i 3D-delen, till exempel ett ljus med riktning, kan den bara stå efter
  alla `GLASS`. Annars ger en `dl_glass` efter den `E_DL_STATE` enligt den frysta meningen.
- Det går att leva med, men det kostar inget att hålla öppet: "`dl_glass` när listan inte har en
  `SCENE` eller när dess senaste opkod inte hör till 3D-delen". I 1.5 är det samma regel, eftersom
  3D-delen bara har de fem opkoderna. Regeln för `dl_light` kan stå kvar.
- Bilaga D gjorde likadant för `dl_mesh`, och bilaga H lade sig då efter. Det är alltså en stil, inte
  ett fel.

**4 (liten, utanför bilagan: grafikkortet, SPEC-11.3.3). Glöden kläms på kortet men inte i
referensen.**

- H.3.4 klämmer inte storlekarna, och referensen behåller dem. Med `exposure` 64 över prover på
  65 504 når de ungefär 4 · 10^6.
- Kortet har storlekarna i 32-bitars flyttal av just det skälet (`gl3d.rs`, `target`, och
  hotanalysens punkt 4). Men det läser varje storlek genom `at` i `IMAGE_ROWS`, som klämmer allt den
  läser till 65 504. Kortets `G` blir därför högst 65 504.
- Med en liten `bloom` (1e-5) skiljer det mer än 16 nivåer i nästan varje mörk pixel. Fallet är
  konstruerat och drabbar bara sidans egen bild.
- Rättning: kläm bara läsningen av själva bilden (`u_hdr` och första `DOWN`). Läs storlekarna utan
  tak.
- Grönt test som visar referensens sida: `review_0081_the_glow_is_not_held_to_a_half_float`. Kortets
  sida har jag läst men inte kört.

**5 (liten, utanför bilagan). Listningen och noten.**

- `docs/ABI-1.5.md` låses till sin SHA-256 vid frysningen. Den saknar ljusets minsta `reach`,
  2^-20 (`m3::MIN_REACH`), som `ABI-1.1.md` har `MIN_NEAR`. Lägg till en rad.
- Låt frysningens commit räkna upp de fem meningar utanför bilagan som den lutar sig mot (se
  tabellen), i CLAUDE.md och i noten.

**Smått.**

- `step(0.0031308, y)` och `step(0.04045, x)` i grafikkortets shaders väljer den andra grenen precis
  på gränsen, där texten säger "≤". Båda grenarna ger samma värde där, och ingen byte hamnar
  exakt på 0,04045.
- Glasets bild blandas utan förmultiplicering i storlekarna (D.7.3:s medelvärde per kanal), så en
  genomskinlig texels färg kan blöda in i sin granne. Det är vad texten säger, och kortet gör
  likadant.

## Vad jag inte kunde pröva

GL-testet (`VY_GL_REQUIRED=1`) och ett riktigt grafikkort. Fynd 4 har jag därför bara läst på
kortet. Inte heller körda: konformansen med Arenas 48 fall, `cargo test --workspace`, macOS och
Windows.

## Mina tester

| Test | |
| --- | --- |
| `review_0081_the_sky_shines_only_with_a_look_and_before_the_fog` | grön, fynd 1: speglingen är H.3.3:s på en nivå när, bara med `LOOK`, och före dimman |
| `review_0081_a_light_is_the_sentence` | grön: H.3.1 på en nivå när i varje pixel, med och utan `LOOK` |
| `review_0081_the_curve_is_the_sentence` | grön: H.3.5 på en nivå när i 200 000 värden, och färre än 0,1 % skiljer |
| `review_0081_the_glow_is_not_held_to_a_half_float` | grön, fynd 4: referensens glöd går förbi 65 504 |

**Rekommendation.** Frys efter fynd 1. Rätta 1 och 2 i ett `spec:`-commit före frysningens commit, och
räkna raderna för bilaga H efter det. Fynd 3 är ditt val, och går bara att ta nu. Fynd 4 och 5 kan tas
efter frysningen, men raden i fynd 5 bör in innan listningen låses.

## Efter granskningen

Skrivet av byggagenten, inte granskaren.

| Fynd | Vad som gjordes |
| --- | --- |
| 1 | SPEC-H.3.3 säger att himlens spegling gäller med `LOOK` och läggs till färgen före dimman, som ljusen i H.3.1, och att dimmans färg med `LOOK` är den i SPEC-D.7.6. Granskarens föreslagna lydelse, i `spec: bilaga H efter granskning 0081`. |
| 2 | SPEC-H.3.5:s kanal heter `q`, och SPEC-H.3.4 kallar `B0` storlek 0 och de mindre storlek 1 till 5. |
| 3 | Mitt beslut, som ägaren kan ändra: `dl_glass` ger `E_DL_STATE` när listans senaste opkod inte hör till 3D-delen. Samma regel i 1.5, och en senare version kan lägga nya opkoder i 3D-delen. |
| 4 | Grafikkortet läser bara bilden själv med taket 65 504 (`frame`); glödens storlekar läses som de är. Granskarens test säger vad som rättades. |
| 5 | `docs/ABI-1.5.md` har ljusets minsta räckvidd, 2^-20, före låsningen. `CLAUDE.md` och `docs/notes/frysning-1.5.md` räknar upp de fem meningarna utanför de frysta delarna: SPEC-6.1.6, 6.5.1, 9.3.2, 9.3.3 och 11.3.3. |

Raderna i `docs/SPEC-fryst.txt` är räknade ur texten efter rättningarna.
