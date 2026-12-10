# Vy-ID steg 2: allt klienten frågar står i klientens egen yta

Gren `vyid5`, ovanpå `vyid4` (`docs/notes/vy-id-2c.md`). Det är beslutet efter granskning 0070,
fynd 9, och granskarens råd om en enda plats för frågor.

## Vad som var fel

- **Lösenordet skrevs i en ruta över sidans övre högra hörn.** När rutan inte visades ritade
  sidan där, och kunde måla en likadan. SPEC-G.2.5 säger att ett lösenord aldrig skrivs i en
  sidas yta.
- **Klienten hade två platser för frågor.** Frågan om identitet stod i klientens rad, där ingen
  sida ritar. Frågorna om nät, urklipp, en obekräftad utgivare och att rensa lagring stod över
  sidans övre del, där en sida kan rita en likadan gul rad. Den som hade lärt sig att en gul
  rad överst i sidan är Vys kunde lita på en ritad.

## Vad som ändrades

- **Inloggningen ligger över flikraden och adressraden**, från kant till kant. Första raden:
  "Vy-ID hos", fältet för ID-tjänsten och knapparna "Logga in", "Skapa konto" och "Avbryt".
  Andra raden: namn och lösenord, vart fält under sitt namn, och till höger vem som frågade.
  Det tjänsten svarar ("Fel namn eller lösenord.") står över fälten, från kant till kant, så
  att det går att läsa helt också i det smalaste fönstret. Vem som är inloggad visas på samma
  plats, lika stort.
- **Ett fält som användaren skriver i följer markören**, och ID-tjänsten visas med slutet av
  sitt namn när fältet inte har tangenterna.
- **Varje fråga står i raden**, i två rader: vad som frågas och om vilken sajt, och vad ett
  svar betyder. Också frågan om en capability nämner nu sajten, för adressen syns inte medan
  frågan står där. En sida som är en fil heter "Sidan".
- **Ingenting av det klienten frågar ligger längre över sidan.** Sökfältet är det enda som gör
  det, och det flyttar sig inte för en fråga.
- **Knappen "Vy-ID" lyser inte längre.** Inloggningen ligger över den. Den stängs med sin egen
  knapp eller med Escape.
- **En fråga räknas som ny när inloggningen har legat över den**, som när adressfältet har
  gömt den (`watch_row`).
- **SPEC-G.2.5** säger var inloggningen sker. **SPEC-11.3.8** gäller nu varje fråga.

## Beslut

- **Två rader, alla bredder.** Samma uppställning i ett fönster på 480 punkter som i ett på
  1 920.
- **Flikarna syns inte medan inloggningen är öppen.** Den tar hela klientens yta, för det är all
  yta klienten har där ingen sida ritar. Sidan får ändå inga tangenter eller klick under tiden.
- **Namnen på fälten viker för det tjänsten svarar.** Ett svar som "Lösenordet ska vara minst
  10 tecken och inte vara namnet." får inte plats bredvid något annat i ett smalt fönster.
- **Frågan täcker bakåt, framåt och ladda om**, också för en fråga om urklipp. Flikarna och
  tangentbordet fungerar, och "Neka" räknas genast.

## Granskarens tester som ändrades

- `review_0070_where_the_login_form_stands_is_not_the_pages_to_paint` är grönt och inte längre
  ignorerat.
- `review_0070_the_other_questions_stand_where_they_stood` höll att de andra frågorna låg kvar
  över sidan. Den heter nu `review_0070_the_other_questions_stand_in_the_row_too` och håller
  det motsatta, som granskaren rådde.
- `review_0070_an_open_panel_has_its_sign_in_the_row` och
  `review_0070_the_lit_button_says_what_the_button_says` handlade om tecknet i raden ovanför
  rutan: frågan där, eller knappen som lyste. Det tecknet finns inte längre, och testerna
  prövade ingenting efter ändringen (granskning 0071 säger det rakt). De är borttagna.
  `review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so` heter nu
  `review_0070_the_login_opens_from_the_row_alone` och håller inloggningen till sin plats.
- `review_0069_the_panel_tells_a_page_nothing_of_who_is_logged_in` krävde att pekaren lämnade
  sidan för rutan. Rutan ligger inte över sidan längre.

Vart och ett säger i sin kommentar vad som ändrades.

## Inte gjort, inte prövat

- Ingen har sett formuläret i ett riktigt fönster.
- Skärmläsare når varken frågan eller formuläret.
- Att klicka i ett fält ställer markören sist, inte där man klickade.

## Efter granskning 0071

Granskningen (`docs/reviews/0071-allt-i-klientens-yta.md`) fann tio saker. Alla är rättade här,
och granskarens nio röda tester är gröna och inte längre ignorerade.

1. **Med grafikkort syntes inte inloggningen** när den öppnades från knappen, och inte det som
   skrevs i den. Fönstret ritar då sidan själv och låter klientens bild vara när inget har
   ändrats i den, och inloggningen räknades inte dit. Nu gör den det (`plain_layer`). Det här
   hade ett riktigt fönster visat direkt; testerna utan fönster gjorde det inte förrän
   granskaren prövade just den vägen.
2. **Ett namn med ett långt sista led visades med sin början**: `bank.example.at…`. Nu står
   det sista ledet alltid kvar helt: `….international`.
3. **Efter ett svar gällde ett ja utan att pekaren flyttats, hur länge som helst.** Undantaget
   gäller nu bara så länge pekaren står stilla, ingen tangent har gått till en sida och ingen
   annan flik har visats.
4. **Lösenordsfältet låg över båda svaren.** Ett klick där fältet stod, när inloggningen var
   klar, blev ett sparat nej. Formuläret är omställt: ID-tjänsten står i första raden, namn och
   lösenord i den andra, och ingenting som går att klicka på står där ett svar står.
5. **En sida kunde ta musen medan formuläret var öppet.** Inget lås ges nu medan inloggningen
   är öppen, och ett lås släpps när den öppnas.
6. **Ett hjälpmedel kunde ge adressfältet tangenterna under formuläret**, och klicka i sidan.
   En begäran om adressfältet stänger nu inloggningen först, och ingen begäran når en sida
   medan formuläret är öppet.
7. **Texter kapades i det smalaste fönstret.** Namnfältet rymmer det längsta namnet, "Inloggad
   som" likaså, och det som är fel med kontot står i två rader. Formulärets rad "Logga in eller
   skapa ett konto." är borta: den hade ingen plats och sade inget som knapparna inte säger.
8. **Ett dubbelklick på "Avbryt" nådde det som låg under**, till exempel en fliks kryss. Ett
   andra klick på samma ställe strax efter att inloggningen stängdes gör nu ingenting.
9. **Märket för en sida som låter syntes inte** medan klienten frågade. Det står nu kvar
   bredvid frågan och inloggningen, kort ("ljud" eller "tystad"), och ett klick tystar fliken.
   Beskedet "Ctrl+W igen stänger fliken" går före: frågan ställs undan och inloggningen stängs
   medan det visas.
10. **Texterna.** SPEC-G.2.5 och SPEC-11.3.8 säger det koden gör. Testet som bär SPEC-11.3.8
    prövar nu varje slags fråga. Guiden, hotanalysen (punkt 17, 18 och nya 20 och 21) och
    kommentarerna beskriver det nya. `spec_8_2_3_capability_question_overlays_and_arms_late`
    heter `spec_8_2_3_a_capability_question_stands_in_the_row_and_arms_late`.

### Granskarens tester som ändrades

- `review_0071_a_click_where_the_password_was_typed_answers_nothing` började med att hålla att
  lösenordsfältet låg över svaren, och klickade där. Det håller nu att inget i formuläret gör
  det, och klickar i fältet där det står.
- `review_0071_the_logins_buttons_stand_clear_of_the_answers` höll samma sak om fältet i sitt
  sista stycke; det håller nu motsatsen.
- `review_0071_the_narrowest_login_says_what_it_says_whole` krävde raden som togs bort, och
  felet med kontot i en rad på hundra tecken. Det kräver formulärets egna ord, och felet i två
  rader.
- `review_0071_the_form_says_what_the_wallet_says_and_whole` kände fältet för ID-tjänsten på
  namnet "ID-tjänst". Det heter "Vy-ID hos" och står kvar när tjänstens svar visas.

### Inte gjort

- Pekarens rörelser och rullning når sidan medan formuläret är öppet, som förut.
- F5, F12, zoom, Ctrl+M, Alt+vänster, Ctrl+Tab och Ctrl+W verkar på fliken under formuläret.
- Ingen har sett något av detta i ett riktigt fönster. Fynd 1 visar vad det kostar.
