//! Every word on the screen, in one place.

use rules::GUARDS;
use vy_sdk::table::{Seat, Why};

pub(crate) const TITLE: &str = "Mitt spel";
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
pub(crate) const AGAIN: &str = "En gång till";
pub(crate) const WORLD: &str = "Ljud";
pub(crate) const MUSIC: &str = "Vind";
pub(crate) const SHAKES: &str = "Bilden skakar när det tar";
pub(crate) const PAUSE: &str = "Paus";
pub(crate) const PAUSE_ROOM: &str = "De andra spelar vidare medan du är här.";
pub(crate) const LIT: &str = "Fyren brinner";
pub(crate) const LOADS: &str = "Kullen växer fram";
pub(crate) const FELL: &str = "Du föll. Du är snart vid stigens början igen.";
pub(crate) const BY_FIRE: &str = "Stå kvar vid fyren tills den brinner";
pub(crate) const TO_FIRE: &str = "Vägen är fri. Gå till fyren";
pub(crate) const LIFE: &str = "Liv";
pub(crate) const ALT: &str = "En tecknad scen på en grön kulle: en stig slingrar sig upp mellan granar och stenar till en murrest och en stenskål på toppen. En svärdsman med röd mantel är på väg upp, och hornprydda skuggvarelser vaktar skålen.";

/// What each act is called, in the order of the page's list.
pub(crate) const ACTS: [&str; 8] = [
    "Framåt",
    "Vänster",
    "Bakåt",
    "Höger",
    "Slå",
    "Rulla undan",
    "Hoppa",
    "Lås blicken",
];

pub(crate) fn guards_left(n: usize) -> alloc::string::String {
    alloc::format!("Vakter: {n} av {GUARDS}")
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
