# Hotanalys: filer som kommer medan sidan körs (ABI 1.10, `res_ready` och `later`)

Bilaga M.4, SPEC-7.3.3 och fältet `later` i SPEC-8.1.2. En ny import, `res_ready` (nr 83), och ingen ny
opkod, händelse eller capability.

## Vad

En stor sida har upp till 128 MB filer (SPEC-4.1.5), och hittills har alla måst vara hämtade innan den
börjar. Med `later` säger sidans manifest vilka den klarar sig utan i början. Klienten hämtar dem medan
sidan körs, och sidan frågar med `res_ready` om en viss fil har kommit. I webbvisningen hämtas samtidigt
varje fil för sig under sin SHA-256, så att webbläsaren behåller dem mellan besök och versioner. Klienten
med fönster hämtar som förut allt före start, och svarar alltid 1.

## Vem kan missbruka

- **En sida utan `net` som vill säga något till sin server.** Fick sidan bestämma vad som hämtas skulle
  ordningen av hämtningarna bära information: vilken av två filer som hämtas först är en bit, och 600
  filer är många. En sida kunde så lämna ut det användaren har skrivit, utan den capability som krävs
  (princip 4).
- **En sida som vill mäta.** När en fil kommer beror på nätet, och på om webbläsaren redan har den.
- **En sajt som byter en fil efter hand.** En fil som kommer när sidan redan körs är inte prövad när
  sidan startar.
- **En sajt som svarar fel, långsamt eller inte alls.** Den kan hålla kvar flikens minne och nät.
- **Någon annan på nätet**, som byter en fil på vägen eller i webbläsarens cache.

## Hur begränsas det

- **Klienten bestämmer ordningen, inte sidan.** Filerna hämtas i manifestets ordning hur sidan än frågar,
  och alla hämtas (SPEC-M.4.3). Det servern ser är att sidan är öppen, och vid vilken fil den slutade
  vara det. Det är nytt: förut kom allt i ett svar. En sida utan `net` som stoppar sig själv vid en vald
  tidpunkt säger ungefär sju bitar per besök med 600 filer, och en som gör sina frames långsamma i en
  takt den väljer syns i hur tätt filerna hämtas: i ett prov kom 12–13 frågor på 160 ms när sidan var
  långsam och 26–33 när den var snabb (granskning 0200, fynd 5). Det är alltså en långsam kanal ut till
  den egna sajten, så länge filerna kommer och bara om webbläsaren inte redan har dem. Den når inte dit
  sidan vill, bara dit den hämtades ifrån. Att hämta i en jämn takt och hämta klart åt en stängd sida
  skulle stänga den och kosta alla andra tid och 100 MB. Ägaren avgör det innan bilagan fryses; till dess
  får det stå så.
  Undantaget är en sida som redan har fått `net` till den origin den kom ifrån: den kan säga vad den vill
  dit ändå, och för den får det sidan väntar på gå först. Kärnan lämnar bara ut vad en sådan sida har
  frågat efter (`Page::asked_for`), så att värden runt den inte kan göra fel.
- **Det sidan kan mäta är litet och hennes eget.** Den får veta när hennes egna filer kommer från hennes
  egen sajt, i steg om en frame. Det säger ungefär hur snabbt nätet är och om sidan har varit öppen här
  förut. Det senare vet sajten redan (den får inga frågor om filerna) och en sida med `storage` också.
  Ingen annan sajts filer kan frågas efter: webbvisningen hämtar bara ur sin egen origin, vad
  manifestets `url` än säger (SPEC-7.3.3).
- **Varje fil prövas när den kommer** mot det signerade manifestet: SHA-256, längd och en bilds mått
  (SPEC-M.4.4), i kärnan och inte i webbläsarens skript. Innan dess finns den inte för sidan. Signaturen
  gäller hela manifestet och prövas före start, så att en fil inte kan bytas mot en annan utan att
  manifestet byts.
- **Vad manifestet säger att filerna väger prövas före den första hämtningen**, och ingen fil läses längre
  än en byte förbi sin längd. Minnet är alltså detsamma som förut som mest: 128 MB.
- **En fil som inte kommer** frågas efter igen, efter 0,5 sekunder och sedan allt glesare till var
  femtonde, högst fyra åt gången; de andra väntar inte på den. Är det rätt fil men manifestet säger
  fel om dess längd eller mått frågas det inte efter den igen. Sidan får aldrig veta varför den dröjer. Har sajten bytt version, så
  att filen inte finns kvar, säger raden ovanför sidan det till användaren.
- **En besökare tar inte sajten från de andra.** Åtta filer på väg till någon med ett långsamt nät höll
  alla serverns trådar. `vy-serve` skickar det som är större än 64 KB på en egen tråd, högst 256 åt gången
  och 256 MB (granskning 0200, fynd 1).
- **Cachen hör till origin.** En sajts filer ligger i webbläsarens egen cache för den sajten, delad efter
  webbläsarens regler, och `/_vy/` svarar med `Cross-Origin-Resource-Policy: same-origin`. En fil som har
  blivit fel i cachen hämtas förbi den.

## Test som bevisar begränsningen

| Begränsning | Test |
| --- | --- |
| Bara en sida med `net` till sin egen origin får säga vad den väntar på | `SPEC-7.3.3: a page runs while the rest of it comes` i `granskning.mjs`; `spec_m_4_3_*` i vy-runtime |
| En fil på väg kan inte läsas, ritas eller spelas | `spec_m_4_2_*` i vy-runtime |
| Fel byte, längd eller mått nekas, före start och efter | `webb_the_web_view_reads_a_page_in_parts_as_the_client_does` i vy-proto (samma svar som klienten); `spec_8_1_2_*` i vy-manifest; testet ovan i `granskning.mjs` |
| En sen fil med fel byte, längd eller mått når aldrig sidan | `spec_m_4_4_*` i vy-proto |
| Den som inte kommer håller inte de andra | `one that never comes does not hold the others` i `granskning.mjs` |
| Åtta långsamma hämtningar håller inte servern | `a_slow_visitor_holds_no_worker` i vy-serve |
| Manifestets storlekar prövas före hämtningen | fallen `declares-too-much` och `says-it-is-a-byte` i samma test |
| En fil som inte kommer frågas efter igen, och en felaktig förbi cachen | `a part that does not come is asked for again` i `granskning.mjs` |
| Äldre sidor får varken importen eller fältet | `spec_4_3_4_*` i vy-runtime; `spec_8_1_2_*` i vy-manifest |
