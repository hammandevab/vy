# Arena 27: sprängdeg, och barrikader som håller

Ägaren 15 december: "Barrikaderna är rätt värdelösa eftersom det bara behövs ett par skott så är
man förbi, kanske skulle krävas någon form av c4 för att spränga upp eller liknande." Och från
listan 14 december: "Att förstöra byggnader med detonering/c4".

## Vad som byggs

- **Barrikaderna håller.** Ett skott tar en tiondel av det det tog av en barrikad, kniven och yxan
  också. En spränggranat tar en fjärdedel av sin smäll (100 av 400), så det krävs tre. En eld tar
  en fjärdedel av det den tog (3 var 250:e ms), så en napalm räcker inte. Dörrar och gipsväggar är
  som förut.
- **Sprängdeg** (`gear::C4`). Den kostar 1 500 i butiken, under Utrustning, och man bär högst en.
  Butiken säljer den bara på banor där något går sönder, alltså inte på Gården.
  Tangenten 9 tar den i handen (handen `weapons::C4_HAND`, 8). Avtryckaren sätter den en halv meter
  framför fötterna, eller vid fötterna om det inte finns plats där, som minan. Den smäller fyra
  sekunder senare (`nade::C4`, slaget 10, en `Nade` som ligger still med sin `fuse`).
  - Smällen slår sönder allt som går sönder inom fyra meter, barrikader, dörrar och gipsväggar.
  - Den skadar som en stor spränggranat: högst 330 inom fem meter (den som står inom två meter utan
    väst slås ut, med väst inom en meter), mindre genom väst. Den tar bort det den spränger först,
    så den skadar också den som står bakom. Den skadar det egna laget som en granat gör.
  - Det andra laget ser den och hör den pipa, allt tätare mot slutet.
- **Bottarna.** En bot vid en barrikad av det andra laget i vägen sätter sprängdeg om den har.
  Varje bot springer bort från lagd sprängdeg inom fem och en halv meter tills den är utom räckhåll,
  vems den än är. Utan sprängdeg går botten någon annanstans i Utslagning; i Zoner tar en
  anfallare den andra zonen en gång per runda, och skjuter annars ner barrikaden, vilket tar en
  stund (en tiondel per skott); i Flaggan skjuter den. En skicklig bot med pengar köper sprängdeg
  ibland, när det andra laget har en människa (bara människor bygger).
- **Den som tar över en bot** får dess sprängdeg.
- **Listan över vem som slog ut vem** säger "Sprängdeg", "Mina" och "Eld" (`weapons::BLAST`,
  `MINED`, `BURNT`), inte "Spränggranat" för allt.
- **Där alla är för sig själva** finns ingen butik och ingen sprängdeg.
- **Tråden.** Version 25. Spelarens egen del säger om den bär sprängdeg. En figur med handen 8
  håller den, och den som ligger är ett av det som flyger och ligger, slaget 10.
- **Sidan.**
  - Raden i butiken, rutan för sprängdegen bredvid granaterna och tangenten 9 (en ny sak i
    Tangenter).
  - Sprängdegen i handen och där den ligger: ett paket med sladdar och en röd lampa som blinkar
    allt fortare.
  - Pipet, och en större smäll.

## Nya banor

Väggar som sprängdegen öppnar kommer med de nya banorna (punkt 3 i planen). Gården har inga.

## Vad det kostade

- `arena.wasm` är 7,07 MB och regelmodulen 893 kB.
- Två nya fall (`sprangdeg`, `sprangdeglagd`). Butikens bilder är omritade, eftersom gruppen Skydd
  heter Utrustning och har en rad till, och Tangenter har en rad till.
- Testet där bottarna sköt ner barrikader heter nu `bots_blow_up_barricades_across_their_way`: varje
  bot har sprängdeg, och barrikaderna sprängs.
- En annan figur som håller sprängdeg ritas med paketet i handen. Höger musknapp gör inget med
  sprängdeg i handen.
