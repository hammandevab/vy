//! Every word on the screen, in one place.

use rules::GUARDS;
use vy_sdk::table::{Seat, Why};

pub(crate) const TITLE: &str = "Kullen";
pub(crate) const LEAD: [&str; 2] = [
    "Fyren på toppen har slocknat, och den vaktas.",
    "Ta dig upp, slå vakterna och tänd den igen.",
];
pub(crate) const NAME: &str = "Ditt namn";
pub(crate) const CODE: &str = "Kod, om någon väntar";
pub(crate) const ALONE: &str = "Spela";
pub(crate) const TOGETHER: &str = "Spela med andra";
pub(crate) const GO_ON: &str = "Fortsätt";
pub(crate) const LEAVE: &str = "Lämna";
pub(crate) const SHELVE: &str = "Spara med Vy-ID";
pub(crate) const SHELVED: &str = "Sparas med ditt Vy-ID";
pub(crate) const WHICH: &str = "Vilket ska gälla?";
pub(crate) const WHICH_WHY: &str =
    "Du har spelat både här och på en annan dator sedan de var lika.";
pub(crate) const HERE: &str = "Det på den här datorn";
pub(crate) const THERE: &str = "Det på ditt konto";
pub(crate) const TOOK: &str = "Det du gjort på en annan dator är här nu.";
pub(crate) const NO_ID: &str = "Du är inte inloggad med Vy-ID.";
pub(crate) const NO_SHELF: &str = "Den här sajten sparar ingenting åt någon.";
pub(crate) const NEWER: &str = "Det på ditt konto är från en nyare sida. Ladda om sidan.";
pub(crate) const TOO_LARGE: &str = "Det är för mycket för att sparas på ditt konto.";
pub(crate) const NO_ROOM: &str = "Det finns ingen plats att spara på. Det du gör nu sparas inte.";
pub(crate) const ASIDE: &str = "Det du hade sparat är från en nyare sida och ligger undanlagt.";
pub(crate) const AGAIN: &str = "En gång till";
pub(crate) const WORLD: &str = "Ljud";
pub(crate) const MUSIC: &str = "Vind";
pub(crate) const SHAKES: &str = "Bilden skakar när det tar";
pub(crate) const PAUSE: &str = "Paus";
pub(crate) const WALK: &str = "Gå";
pub(crate) const LOOK: &str = "Se dig om";
pub(crate) const RUSH: &str = "Rusa";
pub(crate) const GUARD: &str = "Vakten";
pub(crate) const GUARD_OPEN: &str = "Vakten, som har tappat balansen";
pub(crate) const GUARD_AIMED: &str = "Vakten du ser på";
pub(crate) const GUARD_AIMED_OPEN: &str = "Vakten du ser på, som har tappat balansen";
pub(crate) const WINDED: &str = "Andning, slut";
pub(crate) const PAUSE_ROOM: &str = "De andra spelar vidare medan du är här.";
pub(crate) const LIT: &str = "Fyren brinner";
pub(crate) const LOADS: &str = "Världen växer fram";
pub(crate) const FELL: &str = "Du föll. Du är snart vid stigens början igen.";
pub(crate) const BY_FIRE: &str = "Stå kvar vid fyren tills den brinner";
pub(crate) const TO_FIRE: &str = "Vägen är fri. Gå till fyren";
pub(crate) const LIFE: &str = "Liv";
pub(crate) const BREATH: &str = "Andning";
pub(crate) const ALT: &str = "En ö i kvällssol med hav runt om: en stig slingrar sig upp för en gräsklädd kulle, mellan granar, lövträd i höstfärger och stenar, till en murrest och en stenskål på toppen. En svärdsman med huva, röd mantel och en lykta vid höften är på väg upp, och krönta vakter i rostigt järn vaktar skålen.";

/// What each act is called, in the order of the page's list.
pub(crate) const ACTS: [&str; 10] = [
    "Framåt",
    "Vänster",
    "Bakåt",
    "Höger",
    "Slå",
    "Rulla undan",
    "Hoppa",
    "Lås blicken",
    "Tungt hugg",
    "Skydd",
];

pub(crate) fn guards_left(n: usize) -> alloc::string::String {
    alloc::format!("Vakter: {n} av {GUARDS}")
}

/// How far one has come, for one who is to choose between two.
pub(crate) fn far(lit: u32, best: u32) -> alloc::string::String {
    let best = best / 60;
    alloc::format!(
        "fyren tänd {lit} gånger, bästa tid {}:{:02}",
        best / 60,
        best % 60
    )
}

/// How it is at the table, when that is something to say.
pub(crate) fn seat(seat: Seat) -> &'static str {
    match seat {
        Seat::Alone | Seat::Plays => "",
        Seat::Joins => "Går in i rummet",
        Seat::Waits => "Rummet svarar inte just nu",
        Seat::Lost(why) => match why {
            Why::Denied => "Sidan fick inte nå sin server",
            Why::Silent => "Ingen svarar på servern",
            Why::Full => "Rummet är fullt",
            Why::NoRooms => "Den här sajten har inga rum för spelet",
            Why::Version(_) => "Rummet har en annan version: ladda om sidan",
            Why::Dropped => "Du tappade platsen i rummet",
            Why::Elsewhere => "Du spelar redan i rummet på ett annat ställe",
            Why::Broken => "Rummet svarar med något som inte går att läsa",
            Why::Status(_) => "Servern sa nej",
        },
    }
}
