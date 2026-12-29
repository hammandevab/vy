//! The room: the game's rules on the site's own server. There is nothing to
//! change here; the game is in `rules/`.

vy_rules::room!(rules::Game, rules::SEATS);
