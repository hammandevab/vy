# Arena 18: agenterna och röken

Gren `agenter`. Ägarens önskemål (13 december): gubbar, armar, händer och vapen som ser
modellerade ut i stället för ett hopplock av sfärer och cylindrar, kanske tre olika agenter på
varje sida; rökgranater som inte briserar i luften, och rök som är utsmält i stället för sfärisk.
Granatkastaren och Sist kvar (en tätare stad, höjder, växter, fordon, en cykel) kommer i egna
grenar.

## Vad som är gjort

- **Sex agenter.** Tre på varje sida, med egna kläder, huvuden och utrustning
  (`figures::PALETTES`, `res/make_figures.py`, `AGENTS`). Blå: plåtväst med magasinfickor, radio
  och headset; mössa, skägg, softshell, slät bröstsele och liten ryggsäck; keps, glasögon, lätt
  väst och vattenblåsa. Röd: stickmössa, bröstsele med fyra fickor och halsduk, uppkavlade ärmar;
  sjal lindad om huvud och hals, tunika med skärp och patronbälte; rakad och skäggig, t-tröja,
  öppen väst, nakna underarmar med klocka och fingerlösa handskar. Vilken agent en figur är följer
  av hur många av dess sida som står före den i rummets lista (`three::agent`), så alla sidor ser
  samma sak utan att något nytt går över tråden.
- **Skulpterade delar.** Varje del är ett avståndsfält (`res/figsdf.py`): kroppen under kläderna av
  rundade former som flyter ihop (axlar, bröst, skulderblad, biceps, vader, käke, kindben, ögonlock,
  näsvingar, läppar, öron), och kläderna som lager på den med veck, rynkor vid armbågar och knän,
  sömmar, fickor och lock, remmar och knappar. Fältet blir en fin yta (surface nets), som tunnas ut
  där den är plan (kvadratiskt fel, Garland–Heckbert) utan att en gräns mellan två material flyttas,
  och hörnen läggs på fältet igen med fältets normaler. Varje hörn bär sitt material och hur mycket
  av himlen en fördjupning släpper in; sidan färgar det per agent. 36 former, 72 000 trianglar, 0,9 MB
  i `res/figurer.vyf` (sidan växer från 3,1 till 4,0 MB, gränsen är 8 MB, SPEC-4.1.4).
- **Speglade lemmar.** En arm eller ett ben är modellerat som det högra, med fickan och märket på
  utsidan, och det vänstra ritas speglat (`rig::sided`), som handen redan var.
- **Hjälmen.** Under en hjälm ritas huvudet utan det agenten bär på det (`part::HEAD_BARE`).
- **Byggordningen.** Varje sidas första agent byggs med det banan behöver (lika många modeller som
  förut), de andra fyra efter, en del per frame; till dess ritas en agent som sidans första.
- **Röken.** En rökgranat går av där den blir liggande, 0,3 s efter (`nade::SETTLE`), senast sex
  sekunder efter kastet (`SMOKE_LATEST`): röken väller upp ur marken i stället för att brisera där
  granaten flög. Molnet är en hög av fjorton tussar som rullar in i varandra (`models::cloud`,
  `cloud_reach`), mörkare nertill och ljusare upptill, ritad där kulan var och lika ogenomskinlig,
  och runt den tolv mjuka tussar i glas: fem låga och breda längs marken, fyra kring mitten och tre
  överst, som vrider sig sakta. Det rullar ut snabbt och avtar mot slutet.

## Mått

- Konformansfallen: dyraste frame 86 % av budgeten (fonsterhopp, som förut), rasteriseringen högst
  66 %. En del av en agent kostar en frame mycket att läsa och ladda upp: tre delar per frame gick
  upp till 137 %, så det är en per frame.
- Musiken blir klar efter högst 460 frames (`review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice`):
  agenternas delar kommer före den, och därför byggs inte huvudet under hjälmen för den agent som
  inte bär något på huvudet (det är huvudet).
- Röken: med sex moln i synfältet höll den första skissen (en hög i 32 × 16 rutor) inte budgeten,
  för sidans egen räkning av vad molnen kostar går triangel för triangel. Högen är nu 24 × 12.

## Öppet

- Vapnen är fortfarande lådor och stänger (`arms.rs`); butikens bild av ett vapen ritas ur samma
  delar, så att de inte kan skilja sig. Att skulptera dem kräver att butikens bild ritas ur något
  annat.
- Höften syns som en kant mot låren framifrån i ljust ljus.
