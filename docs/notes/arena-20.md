# Arena 20: spurt, glidning och klättring

Gren `rorelse`. Ägarens önskemål (14 december), punkt 4 av 7: glidning, klättring och
"tactical sprint" med en uthållighetsmätare. Det första av de nya rörelserna; förstörbara väggar,
barrikader, fraktionerna och de nya banorna kommer efter.

## Vad som är gjort

- **Andningen och spurten i reglerna** (`rules/src/motion.rs`). En figur har en andning
  (`Motion::stamina`), räknad i millisekunder spurt: hel är den 5 000. Den går ner en per ms medan
  figuren spurtar och kommer tillbaka en varannan ms från 1,2 sekunder efter spurten. Spurten är
  35 % fortare än figurens löpfart med det den har i handen (`SPRINT_SPEED`). Den börjar bara med
  minst 500 kvar, springande (inte smygande), utan sikte uppe och utan cykel, och slutar av sig själv
  när andningen tar slut. `Input::Move` har en ny flagga, `sprint`: spelaren ber om spurt.
- **Glidningen.** Ducka i en spurt på marken: figuren glider åt det håll den sprang, i tre delar
  (300 ms i 1,7 gånger löpfarten, 250 i 1,25, 250 i 0,8), ungefär fem meter med kniven, vad
  tangenterna än säger. Ett hopp avbryter den. Efter den duckar figuren om tangenterna säger det.
- **Allt utan tick.** Andningens slut och glidningens delar är ögonblick då det figuren vill av
  marken ändras av sig självt (`Motion::next_change`), och motorn hoppar till dem som till slutet av
  en omladdning. Ett drag som når bakåt och börjar en glidning vars första del redan är över tas
  ögonblick för ögonblick fram till nu (`State::motion_since`). Ett test jämför motorn med ett
  tick i taget genom hundratals slumpade spurter och glidningar
  (`sprints_and_slides_are_the_same_skipped_and_ticked`).
- **Klättringen** (`geo::Ground::leap_speed`). Ett hopp mot en kant mellan 1,0 och 1,9 meter över
  fötterna, med plats ovanpå för en duckande figur, börjar fortare: den långsammaste av tre
  hastigheter (340, 380, 420 mot hoppets 300) som tar fötterna inom ett halvt steg från kanten, så
  att figuren kliver upp som i en trappa. Bara spelare: bottarnas vägar räknar med vanliga hopp.
- **Bottarna** spurtar inte och klättrar inte. Det kan komma, men deras vägar och balansen i
  rundorna är prövade utan.
- **Tråden.** Version 17: ett drag säger om spelaren vill spurta, och varje figur bär sin andning,
  om den spurtar eller glider och sin spelares önskan (12 byte till per figur).
- **Sidan.** V spurtar, liksom två snabba tryck på framåt (300 ms). Sidan ber om spurt bara med
  framåt nedtryckt, springande, utan sikte, utan cykel och med avtryckaren släppt, och slutar be
  när andningen tar slut och efter en glidning. Den räknar sin egen figurs andning, spurt och
  glidning som rummet (`Client::my_wants`, `my_motion`), och klättringen med samma funktion som
  rummet; testerna visar att sidan och rummet är överens på enheten när rummet tagit alla drag.
- **Det man ser.** Ett tunt streck under hälsan visar andningen medan den inte är hel, rött under en
  halv sekund. I spurten bärs vapnet lågt och snett över kroppen och studsar mer; i glidningen lutar
  det. Andra figurer lutar sig in i spurten med vapnet lågt, och glider sittande med det ena benet
  framför sig (`rig::Stance::sprint`, `slide`, `three::run_pose`).
- **Ljuden** (`res/make_sounds.py`). Glidning mot gräs, sand, sten, trä och metall, tung andning när
  andningen tar slut, och händer och fötter mot en kant. Sju ljud, fjorton tagningar; `ljud.vyl` är
  1,64 MB (förut 1,44), och det sidan lämnar till klienten 13,5 MB av 16 MiB (SPEC-F.2.2).
- **Cykeln** (granskning 0088, fynd 8, ägarens beslut som jag tog): tangenterna går bara framåt och
  bakåt på en cykel, bakåt i halv fart.

## Mått

- Fallen `spurt` och `glid` kostar 66 % av en bild. `tangenter` har en rad till (Spurta).
- Sidan är 5,26 MB (gränsen 8 MB), rummets modul 733 kB.

## Att pröva

- `cargo run -p arena-rules --example moment -- 3 7200 map:0 buy sprint` och `... slide` ger
  rummets svar mitt i en spurt och en glidning.
