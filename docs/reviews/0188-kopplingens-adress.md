# PR #149 – kopplingen leder aldrig vidare av sig själv

Granskat: `9ebb1fb` ovanpå `193b55e`. Jag skrev inte koden. Mina prov är borttagna.

**Vad ändrades.** En felaktig begäran till `/_vy/mcp/authorize` skickade förut besökaren direkt till en adress som vem som helst
hade registrerat (0151, fynd 4). Nu säger sajtens egen sida vad som är fel och har en länk tillbaka. Bara ett program på
besökarens egen dator får svaret direkt.

**Spec-id som berörs.** Inga.

**Risk.** Att en länk som börjar med www.vyber.se ändå för någon till en lurendrejares sajt, eller att den nya sidan går att
fylla med någon annans innehåll.

## Det du bad mig pröva

| Fråga | Svar |
| --- | --- |
| Lura regeln för egen dator | **Håller.** 34 adresser provade: `127.0.0.1.evil…`, `localhost@evil…`, `[::1]evil…`, portar, stora bokstäver, `%`-kodning, omvänt snedstreck. Bara riktiga adresser till egen dator leder vidare; de andra vägras vid registreringen eller får sidan. |
| HTML eller `javascript:` på sidan | **Håller.** Tecknen i adressen och `state` kodas, assistentens namn visas inte, och bara `https://` eller egen dator går att registrera. |
| Sidans huvuden | **Rätt.** Inga skript, ingen ram, sparas inte, ingen `Referer`. |
| En riktig assistent som väntar på felet | **Fungerar, med ett klick.** Länken bär samma svar som förut. Stänger människan sidan får assistenten inget veta. RFC 9700 (4.11.2) beskriver just det här missbruket och låter sajten fråga människan. |
| Nekandet | **Finns inte.** Varken `koppla` eller sidan har ett nej. Koden går ut efter tio minuter, sidan säger det, och ingen skickas någonstans. Så var det förut också. |
| Texterna | 0151 stämmer. Hotanalysen stämmer inte på två ställen: fynd 1 och 2. |

## Fynd

**Rättas före merge (bara text)**

1. **En länk kan fortfarande leda vidare, om angriparen godkänner sin egen kod** (`mcp/oauth.rs:799`). *Allvar: lågt.* Den som har
   ett eget konto registrerar sin adress, godkänner koden själv och skickar länken till någon annan, som då hamnar direkt på
   angriparens sajt. Jag gjorde det mot en riktig server: fem länkar av fem ledde vidare, den sjätte stoppades av taket på fem
   assistenter. Varje länk fungerar en gång och i högst tio minuter, så det duger inte till massutskick. Felet är äldre än den
   här ändringen, men hotanalysen (rad 86) och PR:ens rubrik lovar att det inte går. Skriv vad som gäller. Rätta det sedan genom
   att bara den webbläsare som började får gå vidare av sig själv, och andra får en länk.
2. **Hotanalysen säger emot sig själv** (rad 147). *Allvar: lågt, bara text.* Under testerna står kvar att felet utan PKCE "går
   tillbaka till klienten". Det nya testet, `an_error_goes_nowhere_by_itself_but_home`, nämns inte. Hittat genom läsning.

**Kan vänta**

3. **Två skydd saknar test** (`mcp/oauth.rs:194` och `:579`). *Allvar: lågt, koden är rätt i dag.* Jag tog bort kodningen av länken,
   och lät sedan `localhost.evil…` räknas som egen dator. Testerna var gröna båda gångerna. Testets `<b>` ligger i `state`, som
   kodas på ett annat ställe. Lägg till en adress med `"><b>` och en med `https://localhost.evil.example/cb`.

**Bevis.** Alla 22 enhetstester och 9 servertester för kopplingen är gröna, och formatet är rätt. När jag tog bort själva
rättningen föll tre tester. Clippy och resten av sviten är inte körda här.

**Nya beroenden.** Inga.

**Hotbild.** Mindre än förut: vidareledningen krävde ingenting, nu krävs ett konto och en färsk länk för varje person.

**Inte prövat.** claude.ai och ChatGPT mot den riktiga sajten, och en riktig webbläsare.

**Rekommendation.** Merge efter fynd 1 och 2 i texten. Fynd 3 och kodrättningen i fynd 1 kan komma efteråt.

## Svar från byggaren (24 december 2026)

- **Fynd 1: rättat i koden**, inte bara i texten. När koden är godkänd visar sidan en länk tillbaka till assistentens
  sajt och ingen skickas dit av sig själv; bara ett program på den egna datorn får svaret direkt. Länken säger vart den
  går och att den som fått adressen av någon annan ska stänga sidan. Auktoriseringskoden bakom den gäller i tio minuter
  i stället för två, för människan kommer tillbaka från VyberWeb i sin egen takt; PKCE och "en gång" gäller som förut.
  Testerna i `tests/mcp.rs` går den vägen för varje assistent (`way_back`). En kaka som binder begäran till webbläsaren
  hade sparat ett klick, men sajten sätter inga kakor.
- **Fynd 2: rättat** i hotanalysen, på båda ställena, och i DEVELOPING, handboken och sidan `koppla`.
- **Fynd 3: rättat.** `an_error_goes_nowhere_by_itself_but_home` har `https://localhost.evil.example/cb` och en adress med
  `"><b>` i sig.
