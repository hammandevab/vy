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
  "Vy-ID", varför formuläret är här, och knapparna "Logga in", "Skapa konto" och "Avbryt".
  Andra raden: ID-tjänst, namn och lösenord, vart fält under sitt namn. Det tjänsten svarar
  ("Fel namn eller lösenord.") står över fälten, från kant till kant, så att det går att läsa
  helt också i det smalaste fönstret. Vem som är inloggad visas på samma plats, lika stort.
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
  1 920. Vid 480 är fälten ungefär 190, 120 och 150 punkter breda.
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
- `review_0070_an_open_panel_has_its_sign_in_the_row`,
  `review_0070_the_lit_button_says_what_the_button_says` och
  `review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so` handlade om tecknet i
  raden ovanför rutan: frågan där, eller knappen som lyste. Nu ligger inloggningen själv i
  raden, och testerna håller den till det.
- `review_0069_the_panel_tells_a_page_nothing_of_who_is_logged_in` krävde att pekaren lämnade
  sidan för rutan. Rutan ligger inte över sidan längre.

Vart och ett säger i sin kommentar vad som ändrades.

## Inte gjort, inte prövat

- Ingen har sett formuläret i ett riktigt fönster.
- Skärmläsare når varken frågan eller formuläret.
- Att klicka i ett fält ställer markören sist, inte där man klickade.
