use rand::Rng;
use rand::seq::IndexedRandom;
use std::fmt;

pub const PLAYERS: usize = 4;
pub const TRACK_LEN: usize = 60;
pub const LANE_LEN: u8 = 4;
pub const CARS_PER_PLAYER: u8 = 4;

/// Marks where an arrow goes in a button label; the UI draws it as a vector arrow.
pub const MOVE_ICON: &str = "→";
/// Like [`MOVE_ICON`], but for a backward move: the UI draws a left-pointing arrow.
pub const BACK_ICON: &str = "←";

pub const PLAYER_NAMES: [&str; PLAYERS] = ["Red", "Yellow", "Green", "Blue"];

/// Track tile each player's cars enter on from the pit.
pub const START_TILES: [u8; PLAYERS] = [0, 15, 30, 45];
/// Last track tile before each player's finale lane.
pub const ENTRANCES: [u8; PLAYERS] = [58, 13, 28, 43];
/// Track tiles between consecutive start tiles.
const SIDE: u8 = (TRACK_LEN / PLAYERS) as u8;

/// Turbos sit 3 tiles ahead of each start. A car bumped off one is launched
/// to the next turbo (or into its finale, if that was its last turbo).
pub const TURBOS: [u8; PLAYERS] = [3, 18, 33, 48];

/// Each oil slick runs from 4 tiles behind a start to 1 tile past it and
/// takes the colour of that start. Landing on the first tile of another
/// player's slick slides you to the end, wiping out every car in the way.
const SLICK_BEHIND: u8 = 4;
const SLICK_AHEAD: u8 = 1;
pub const SLICK_LEN: u8 = SLICK_BEHIND + SLICK_AHEAD + 1;

fn wrap(tile: i16) -> u8 {
    tile.rem_euclid(TRACK_LEN as i16) as u8
}

/// Track tiles of `owner`'s oil slick, from first to last.
pub fn slick_tiles(owner: usize) -> impl Iterator<Item = u8> {
    let first = START_TILES[owner] as i16 - SLICK_BEHIND as i16;
    (0..SLICK_LEN as i16).map(move |i| wrap(first + i))
}

/// The owner of the slick that starts on `tile`, if any.
fn slick_starting_at(tile: u8) -> Option<usize> {
    (0..PLAYERS).find(|&owner| slick_tiles(owner).next() == Some(tile))
}

/// End of the slide if `player` lands on `tile`, or `None` if they just stop there.
pub fn slide_end(player: u8, tile: u8) -> Option<u8> {
    let owner = slick_starting_at(tile).filter(|&o| o != player as usize)?;
    slick_tiles(owner).last()
}

pub fn is_turbo(tile: u8) -> bool {
    TURBOS.contains(&tile)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Pit,
    Track(u8),
    Finale(u8),
    Endzone,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Location::Pit => write!(f, "Pit"),
            Location::Track(t) => write!(f, "Tile {t}"),
            Location::Finale(i) => write!(f, "Finale {i}"),
            Location::Endzone => write!(f, "Endzone"),
        }
    }
}

/// Spaces `player`'s car at `loc` still has to travel to reach the endzone.
fn distance_to_endzone(player: u8, loc: Location) -> Option<i16> {
    let entrance = ENTRANCES[player as usize] as i16;
    match loc {
        Location::Pit => None,
        Location::Track(t) => {
            Some((entrance - t as i16).rem_euclid(TRACK_LEN as i16) + LANE_LEN as i16 + 1)
        }
        Location::Finale(i) => Some((LANE_LEN - i) as i16),
        Location::Endzone => Some(0),
    }
}

/// How many spaces (negative = backward) take `player`'s car from `from` to
/// `to`, or `None` if no single roll does. Forward moves are preferred.
fn step_delta(player: u8, from: Location, to: Location) -> Option<i8> {
    (1..=12)
        .chain((1..=9).map(|n| -n))
        .find(|&d| step(player, from, d) == Some(to))
}

/// The arrow marker for `player` moving a car from `from` to `to`.
fn arrow(player: u8, from: Location, to: Location) -> &'static str {
    match step_delta(player, from, to) {
        Some(d) if d < 0 => BACK_ICON,
        _ => MOVE_ICON,
    }
}

/// Inverse of [`distance_to_endzone`].
fn location_at_distance(player: u8, dist: i16) -> Location {
    let lane = LANE_LEN as i16;
    match dist {
        0 => Location::Endzone,
        d if d <= lane => Location::Finale((lane - d) as u8),
        d => {
            let entrance = ENTRANCES[player as usize] as i16;
            Location::Track((entrance - (d - lane - 1)).rem_euclid(TRACK_LEN as i16) as u8)
        }
    }
}

/// Where `player`'s car at `from` ends up after moving `delta` spaces
/// (negative = backward). `None` if the car can't make that move.
fn step(player: u8, from: Location, delta: i8) -> Option<Location> {
    if from == Location::Endzone {
        return None;
    }
    let dist = distance_to_endzone(player, from)? - delta as i16;
    (dist >= 0).then(|| location_at_distance(player, dist))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    pub track: [Option<u8>; TRACK_LEN],
    pub pit: [u8; PLAYERS],
    pub finale: [[bool; LANE_LEN as usize]; PLAYERS],
    pub endzone: [u8; PLAYERS],
}

impl Default for Board {
    fn default() -> Self {
        Self {
            track: [None; TRACK_LEN],
            pit: [CARS_PER_PLAYER; PLAYERS],
            finale: [[false; LANE_LEN as usize]; PLAYERS],
            endzone: [0; PLAYERS],
        }
    }
}

impl Board {
    /// `player`'s cars that can still move (on the track or in the finale lane).
    fn movable_cars(&self, player: u8) -> Vec<Location> {
        let on_track = (0..TRACK_LEN)
            .filter(|&t| self.track[t] == Some(player))
            .map(|t| Location::Track(t as u8));
        let in_finale = (0..LANE_LEN)
            .filter(|&i| self.finale[player as usize][i as usize])
            .map(Location::Finale);
        on_track.chain(in_finale).collect()
    }

    fn can_land(&self, player: u8, loc: Location) -> bool {
        match loc {
            Location::Pit => false,
            // Your own car normally blocks you, unless it's on a turbo (you launch it).
            Location::Track(t) => is_turbo(t) || self.track[t as usize] != Some(player),
            Location::Finale(i) => !self.finale[player as usize][i as usize],
            Location::Endzone => true,
        }
    }

    /// Plays `m` for `player`.
    fn apply(&mut self, player: u8, m: Move) {
        match m {
            Move::Step { from, to } => {
                self.move_car(player, from, to);
            }
            Move::Swap { mine, theirs } => self.swap(mine, theirs),
            Move::Split { first, second } => {
                self.move_car(player, first.0, first.1);
                self.move_car(player, second.0, second.1);
            }
            Move::Pinch { tile } => {
                self.pit[player as usize] -= 1;
                self.land(player, tile, false);
            }
        }
    }

    /// Swaps two cars on the track. Both count as landing, so either may slide.
    fn swap(&mut self, mine: u8, theirs: u8) {
        let me = self.track[mine as usize]
            .take()
            .expect("swap from an empty tile");
        let them = self.track[theirs as usize]
            .take()
            .expect("swap with an empty tile");
        self.land(me, theirs, false);
        self.land(them, mine, false);
    }

    fn send_to_pit(&mut self, car: u8) {
        self.pit[car as usize] += 1;
    }

    /// Moves `player`'s car and resolves everything the landing sets off.
    /// Returns where the car finally ends up (which differs from `to` after a slide).
    fn move_car(&mut self, player: u8, from: Location, to: Location) -> Location {
        let p = player as usize;
        match from {
            Location::Pit => self.pit[p] -= 1,
            Location::Track(t) => self.track[t as usize] = None,
            Location::Finale(i) => self.finale[p][i as usize] = false,
            Location::Endzone => self.endzone[p] -= 1,
        }
        match to {
            Location::Pit => self.pit[p] += 1,
            Location::Track(t) => return Location::Track(self.land(player, t, true)),
            Location::Finale(i) => self.finale[p][i as usize] = true,
            Location::Endzone => self.endzone[p] += 1,
        }
        to
    }

    /// Puts `player`'s car on track `tile`, bumping whoever is there and
    /// sliding if it's another player's slick. `turbo` is false for pinches,
    /// which send a car on a turbo straight back to its pit.
    fn land(&mut self, player: u8, tile: u8, turbo: bool) -> u8 {
        if let Some(end) = slide_end(player, tile) {
            let owner = slick_starting_at(tile).expect("slide_end implies a slick");
            for t in slick_tiles(owner) {
                if let Some(car) = self.track[t as usize].take() {
                    self.send_to_pit(car);
                }
            }
            self.track[end as usize] = Some(player);
            return end;
        }

        if let Some(car) = self.track[tile as usize].take() {
            if turbo && is_turbo(tile) {
                self.launch(car, tile);
            } else {
                self.send_to_pit(car);
            }
        }
        // A turbo chain that wrapped all the way round can leave a car here.
        if let Some(car) = self.track[tile as usize].replace(player) {
            self.send_to_pit(car);
        }
        tile
    }

    /// Launches `car` off the turbo at `tile`: into its finale lane if this was
    /// its last turbo before the entrance, otherwise to the next turbo (launching
    /// any car already there in turn).
    fn launch(&mut self, car: u8, tile: u8) {
        let c = car as usize;
        let to_entrance = wrap(ENTRANCES[c] as i16 - tile as i16);
        if to_entrance < SIDE {
            match self.finale[c].iter().position(|&taken| !taken) {
                Some(spot) => self.finale[c][spot] = true,
                None => self.send_to_pit(car), // unreachable with 4 cars, but stay safe
            }
            return;
        }
        let next = wrap(tile as i16 + SIDE as i16);
        if let Some(occupant) = self.track[next as usize].take() {
            self.launch(occupant, next);
        }
        match self.track[next as usize] {
            // The chain came back round to here; the last car in line is out.
            Some(_) => self.send_to_pit(car),
            None => self.track[next as usize] = Some(car),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    Step {
        from: Location,
        to: Location,
    },
    Swap {
        mine: u8,
        theirs: u8,
    },
    Split {
        first: (Location, Location),
        second: (Location, Location),
    },
    Pinch {
        tile: u8,
    },
}

pub struct Game {
    pub board: Board,
    pub turn: u8,
    pub roll: u8,
    pub round: u32,
    pub winner: Option<u8>,
    pub options: Vec<Move>,
    pub is_ai: [bool; PLAYERS],
}

impl Game {
    pub fn new() -> Self {
        let mut game = Self {
            board: Board::default(),
            turn: 0,
            roll: 0,
            round: 1,
            winner: None,
            options: Vec::new(),
            is_ai: [false, true, true, true],
        };
        game.roll_dice();
        game
    }

    pub fn current_is_ai(&self) -> bool {
        self.winner.is_none() && self.is_ai[self.turn as usize]
    }

    /// Whether a human is choosing from `options` right now.
    pub fn has_human_options(&self) -> bool {
        self.winner.is_none() && !self.current_is_ai() && !self.options.is_empty()
    }

    /// The short label for an option button.
    pub fn describe(&self, m: &Move) -> String {
        let p = self.turn;
        let owner = |t: u8| PLAYER_NAMES[self.board.track[t as usize].unwrap_or(0) as usize];
        let slick_note = |t: u8| {
            slide_end(p, t)
                .map(|end| format!(" (slick to Tile {end})"))
                .unwrap_or_default()
        };
        match *m {
            Move::Step { from, to } => {
                format!(
                    "{from} {} {to}{}",
                    arrow(p, from, to),
                    self.landing_note(to)
                )
            }
            Move::Swap { mine, theirs } => format!(
                "Swap Tile {mine} with {} at Tile {theirs}{}",
                owner(theirs),
                slick_note(theirs)
            ),
            Move::Split {
                first: (a, a_to),
                second: (b, b_to),
            } => format!(
                "{a} {} {a_to}{}  ·  {b} {} {b_to}",
                arrow(p, a, a_to),
                self.landing_note(a_to),
                arrow(p, b, b_to)
            ),
            Move::Pinch { tile } => {
                format!("Pinch {} at Tile {tile}{}", owner(tile), slick_note(tile))
            }
        }
    }

    /// The cars `m` picks up and where they finally come to rest (after any
    /// slide), for highlighting on the board.
    pub fn move_path(&self, m: &Move) -> (Vec<Location>, Vec<Location>) {
        let land = |to: Location| match to {
            Location::Track(t) => Location::Track(slide_end(self.turn, t).unwrap_or(t)),
            other => other,
        };
        match *m {
            Move::Step { from, to } => (vec![from], vec![land(to)]),
            Move::Swap { mine, theirs } => (
                vec![Location::Track(mine), Location::Track(theirs)],
                vec![land(Location::Track(theirs))],
            ),
            Move::Split { first, second } => {
                (vec![first.0, second.0], vec![land(first.1), land(second.1)])
            }
            Move::Pinch { tile } => (vec![Location::Pit], vec![land(Location::Track(tile))]),
        }
    }

    /// What the current roll lets you do.
    pub fn roll_rules(&self) -> String {
        let n = self.roll;
        match n {
            1 | 12 => format!(
                "Move a car out of pit row onto your start tile, or move a car {n} {} forward.",
                if n == 1 { "space" } else { "spaces" }
            ),
            3 => "Move a car 3 spaces forward, then take another turn.".into(),
            6 => "Move a car 6 spaces forward or 9 spaces back.".into(),
            7 => "Move a car 7 spaces forward, or swap one of your cars with another player's car."
                .into(),
            8 => "Move a car 8 spaces forward, or split the 8 between two of your cars.".into(),
            9 => "Move a car 9 spaces forward or 6 spaces back.".into(),
            11 => "Move a car 11 spaces forward or 1 space back.".into(),
            13 => "Pinch! Move a car out of pit row onto any tile with another player's car, \
                   sending that car back to its pit row."
                .into(),
            _ => format!("Move a car {n} spaces forward."),
        }
    }

    /// A plain-English account of `m` and everything it sets off.
    pub fn explain(&self, m: &Move) -> String {
        let player = self.turn;
        let name = |p: u8| PLAYER_NAMES[p as usize];
        let owner = |t: u8| self.board.track[t as usize].unwrap_or(player);
        let mut text = match *m {
            Move::Step { from, to } => self.explain_step(from, to),
            Move::Swap { mine, theirs } => {
                let them = owner(theirs);
                let mut text = format!(
                    "Trade places with {}'s car: yours goes to Tile {theirs}, theirs comes to Tile {mine}.",
                    name(them)
                );
                if let Some(end) = slide_end(player, theirs) {
                    text += &format!(" Your car hits an oil slick and slides to Tile {end}.");
                }
                if let Some(end) = slide_end(them, mine) {
                    text += &format!(" Their car hits an oil slick and slides to Tile {end}.");
                }
                text
            }
            Move::Split { first, second } => format!(
                "Split the 8 between two cars. {} Then: {}",
                self.explain_step(first.0, first.1),
                self.explain_step(second.0, second.1)
            ),
            Move::Pinch { tile } => {
                let mut text = format!(
                    "Bring a car out of pit row and pinch {}'s car on Tile {tile}.",
                    name(owner(tile))
                );
                if let Some(end) = slide_end(player, tile) {
                    text += &format!(" It's on an oil slick, so you slide to Tile {end}.");
                }
                text
            }
        };

        // Play it out on a copy of the board to report what actually happens.
        let mut after = self.board;
        after.apply(player, *m);
        let leaving_pit = match *m {
            Move::Pinch { .. } => 1,
            Move::Step {
                from: Location::Pit,
                ..
            } => 1,
            _ => 0,
        };
        for p in 0..PLAYERS as u8 {
            let i = p as usize;
            let mut sent = after.pit[i] as i32 - self.board.pit[i] as i32;
            if p == player {
                sent += leaving_pit;
            }
            if sent > 0 && p == player {
                let goes = if sent == 1 { "goes" } else { "go" };
                text += &format!(" {sent} of your own cars {goes} back to pit row.");
            } else if sent > 0 {
                let cars = if sent == 1 { "car" } else { "cars" };
                text += &format!(" Sends {sent} {} {cars} back to pit row.", name(p));
            }
            let launched = after.finale[i].iter().filter(|&&f| f).count() as i32
                - self.board.finale[i].iter().filter(|&&f| f).count() as i32;
            if p != player && launched > 0 {
                text += &format!(" Launches {} into its finale lane.", name(p));
            }
        }
        if after.endzone[player as usize] == CARS_PER_PLAYER {
            text += " That's your last car home, so you win!";
        }
        text
    }

    /// Describes one car's move from `from` to `to`, not counting its effects on other cars.
    fn explain_step(&self, from: Location, to: Location) -> String {
        let player = self.turn;
        let place = |loc: Location| match loc {
            Location::Endzone => "the endzone".to_string(),
            other => other.to_string(),
        };
        let mut text = match from {
            Location::Pit => format!("Bring a car out of pit row onto {}.", place(to)),
            _ => {
                let delta = step_delta(player, from, to).unwrap_or(0);
                let (dir, n) = if delta < 0 {
                    ("back", -delta)
                } else {
                    ("forward", delta)
                };
                let spaces = if n == 1 { "space" } else { "spaces" };
                format!(
                    "Move your car on {} {dir} {n} {spaces} to {}.",
                    place(from),
                    place(to)
                )
            }
        };
        if let Location::Track(t) = to {
            if let Some(end) = slide_end(player, t) {
                let owner = PLAYER_NAMES[(0..PLAYERS)
                    .find(|&o| slick_tiles(o).next() == Some(t))
                    .unwrap_or(0)];
                text += &format!(
                    " It hits {owner}'s oil slick and slides to Tile {end}, wiping out every car on it."
                );
            } else if let Some(car) = self.board.track[t as usize].filter(|_| is_turbo(t)) {
                let who = if car == player {
                    "Your car there".to_string()
                } else {
                    format!("{}'s car there", PLAYER_NAMES[car as usize])
                };
                text += &format!(" {who} is on a turbo and gets launched ahead.");
            }
        }
        text
    }

    /// What landing on `to` will set off, e.g. " (slick to Tile 1)".
    fn landing_note(&self, to: Location) -> String {
        let Location::Track(t) = to else {
            return String::new();
        };
        if let Some(end) = slide_end(self.turn, t) {
            return format!(" (slick to Tile {end})");
        }
        match self.board.track[t as usize] {
            Some(car) if is_turbo(t) => format!(" (launch {})", PLAYER_NAMES[car as usize]),
            Some(car) => format!(" (bump {})", PLAYER_NAMES[car as usize]),
            None => String::new(),
        }
    }

    fn roll_dice(&mut self) {
        self.roll = rand::rng().random_range(1..=13);
        self.generate_options();
    }

    fn generate_options(&mut self) {
        self.options.clear();
        if self.winner.is_some() {
            return;
        }

        let player = self.turn;
        let p = player as usize;
        let board = &self.board;
        let opponent_tiles = || {
            (0..TRACK_LEN as u8)
                .filter(move |&t| matches!(board.track[t as usize], Some(o) if o != player))
        };

        if self.roll == 13 {
            if board.pit[p] > 0 {
                self.options
                    .extend(opponent_tiles().map(|tile| Move::Pinch { tile }));
            }
            return;
        }

        if matches!(self.roll, 1 | 12) {
            let to = Location::Track(START_TILES[p]);
            if board.pit[p] > 0 && board.can_land(player, to) {
                self.options.push(Move::Step {
                    from: Location::Pit,
                    to,
                });
            }
        }

        let cars = board.movable_cars(player);
        let mut deltas = vec![self.roll as i8];
        match self.roll {
            6 => deltas.push(-9),
            9 => deltas.push(-6),
            11 => deltas.push(-1),
            _ => {}
        }
        for &from in &cars {
            for &delta in &deltas {
                if let Some(to) = step(player, from, delta)
                    && board.can_land(player, to)
                {
                    self.options.push(Move::Step { from, to });
                }
            }
        }

        if self.roll == 7 {
            for &car in &cars {
                if let Location::Track(mine) = car {
                    self.options
                        .extend(opponent_tiles().map(|theirs| Move::Swap { mine, theirs }));
                }
            }
        }

        if self.roll == 8 {
            for (i, &a) in cars.iter().enumerate() {
                for &b in &cars[i + 1..] {
                    for n in 1..8 {
                        // Try both orders: the second car may land where the first one left.
                        if let Some(m) = self
                            .try_split(a, n, b, 8 - n)
                            .or_else(|| self.try_split(b, 8 - n, a, n))
                        {
                            self.options.push(m);
                        }
                    }
                }
            }
        }
    }

    fn try_split(&self, a: Location, a_steps: i8, b: Location, b_steps: i8) -> Option<Move> {
        let player = self.turn;
        let a_to = step(player, a, a_steps).filter(|&to| self.board.can_land(player, to))?;
        let mut after = self.board;
        let a_end = after.move_car(player, a, a_to);
        // The first half may have wiped out or launched the second car.
        let b_still_there = match b {
            Location::Track(t) => after.track[t as usize] == Some(player),
            Location::Finale(i) => after.finale[player as usize][i as usize],
            _ => false,
        };
        if a_end == b || !b_still_there {
            return None;
        }
        let b_to = step(player, b, b_steps).filter(|&to| after.can_land(player, to))?;
        Some(Move::Split {
            first: (a, a_to),
            second: (b, b_to),
        })
    }

    pub fn play(&mut self, m: Move) {
        let player = self.turn;
        self.board.apply(player, m);

        if self.board.endzone[player as usize] == CARS_PER_PLAYER {
            self.winner = Some(player);
            self.options.clear();
        } else if self.roll == 3 {
            // A 3 earns another move ticket.
            self.roll_dice();
        } else {
            self.next_turn();
        }
    }

    pub fn pass(&mut self) {
        self.next_turn();
    }

    fn next_turn(&mut self) {
        self.turn = (self.turn + 1) % PLAYERS as u8;
        if self.turn == 0 {
            self.round += 1;
        }
        self.roll_dice();
    }

    /// Picks a move for the AI; `None` means it has to pass.
    pub fn ai_choice(&self) -> Option<Move> {
        self.options.choose(&mut rand::rng()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_roundtrips() {
        for player in 0..PLAYERS as u8 {
            for t in 0..TRACK_LEN as u8 {
                let loc = Location::Track(t);
                let d = distance_to_endzone(player, loc).unwrap();
                assert_eq!(location_at_distance(player, d), loc);
            }
        }
    }

    #[test]
    fn steps_into_finale_and_endzone() {
        // Red's entrance is 58: one step lands in Finale 0, five lands in the endzone.
        assert_eq!(step(0, Location::Track(58), 1), Some(Location::Finale(0)));
        assert_eq!(step(0, Location::Track(58), 5), Some(Location::Endzone));
        assert_eq!(step(0, Location::Track(58), 6), None);
        assert_eq!(step(0, Location::Finale(3), 1), Some(Location::Endzone));
    }

    #[test]
    fn backward_wraps_and_leaves_finale() {
        assert_eq!(step(0, Location::Track(2), -9), Some(Location::Track(53)));
        assert_eq!(step(0, Location::Finale(0), -1), Some(Location::Track(58)));
        assert_eq!(step(0, Location::Finale(1), -6), Some(Location::Track(54)));
        assert_eq!(step(0, Location::Endzone, -1), None);
        assert_eq!(arrow(0, Location::Track(1), Location::Track(55)), BACK_ICON);
        assert_eq!(arrow(0, Location::Track(59), Location::Track(3)), MOVE_ICON);
        assert_eq!(
            arrow(0, Location::Finale(1), Location::Track(54)),
            BACK_ICON
        );
        // A car pushed back behind its own start is now close to its entrance.
        assert_eq!(step(0, Location::Track(53), 7), Some(Location::Finale(1)));
        // ...but tile 59 is past Red's entrance, so it has to lap the board.
        assert_eq!(step(0, Location::Track(59), 4), Some(Location::Track(3)));
    }

    #[test]
    fn split_can_land_on_vacated_tile() {
        let mut game = Game::new();
        game.board.pit[0] = 2;
        game.board.track[10] = Some(0);
        game.board.track[13] = Some(0);
        game.roll = 8;
        game.turn = 0;
        game.generate_options();
        let a = Location::Track(10);
        let b = Location::Track(13);
        assert!(game.options.iter().any(|m| matches!(
            m,
            Move::Split { first: (f, _), second: (s, Location::Track(13)) } if *f == b && *s == a
        )));
    }

    #[test]
    fn bump_returns_car_to_pit() {
        let mut board = Board {
            pit: [3, 3, 4, 4],
            ..Default::default()
        };
        board.track[5] = Some(1);
        board.track[0] = Some(0);
        board.move_car(0, Location::Track(0), Location::Track(5));
        assert_eq!(board.track[5], Some(0));
        assert_eq!(board.pit[1], 4);
    }

    /// A board with the given (tile, player) cars on the track and everyone else in the pits.
    fn board_with(cars: &[(u8, u8)]) -> Board {
        let mut board = Board::default();
        for &(tile, player) in cars {
            board.track[tile as usize] = Some(player);
            board.pit[player as usize] -= 1;
        }
        board
    }

    #[test]
    fn slick_slides_and_wipes_everything() {
        // Red's slick runs 56..=1. Yellow lands on 56; Red at 57 and Yellow's own car at 0 are wiped.
        let mut board = board_with(&[(50, 1), (57, 0), (0, 1), (5, 2)]);
        let end = board.move_car(1, Location::Track(50), Location::Track(56));
        assert_eq!(end, Location::Track(1));
        assert_eq!(board.track[1], Some(1));
        assert_eq!(board.track[57], None);
        assert_eq!(board.track[0], None);
        assert_eq!(board.track[5], Some(2));
        assert_eq!(board.pit, [4, 3, 3, 4]);
    }

    #[test]
    fn own_slick_is_safe() {
        let mut board = board_with(&[(50, 0)]);
        let end = board.move_car(0, Location::Track(50), Location::Track(56));
        assert_eq!(end, Location::Track(56));
    }

    #[test]
    fn turbo_launch_chains() {
        // Red lands on Yellow at turbo 18; Yellow launches to 33 and launches Green to 48.
        let mut board = board_with(&[(10, 0), (18, 1), (33, 2)]);
        board.move_car(0, Location::Track(10), Location::Track(18));
        assert_eq!(board.track[18], Some(0));
        assert_eq!(board.track[33], Some(1));
        assert_eq!(board.track[48], Some(2));
        assert_eq!(board.pit, [3, 3, 3, 4]);
    }

    #[test]
    fn last_turbo_launches_into_finale() {
        // 48 is Red's last turbo before its entrance at 58.
        let mut board = board_with(&[(40, 1), (48, 0)]);
        board.finale[0][0] = true;
        board.pit[0] -= 1;
        board.move_car(1, Location::Track(40), Location::Track(48));
        assert!(board.finale[0][1]);
        assert_eq!(board.pit[0], 2);
    }

    #[test]
    fn pinch_on_turbo_goes_to_pit() {
        let mut game = Game::new();
        game.board = board_with(&[(18, 1)]);
        game.turn = 0;
        game.roll = 13;
        game.play(Move::Pinch { tile: 18 });
        assert_eq!(game.board.track[18], Some(0));
        assert_eq!(game.board.track[33], None);
        assert_eq!(game.board.pit, [3, 4, 4, 4]);
    }

    #[test]
    fn can_land_on_own_car_on_turbo() {
        let mut game = Game::new();
        game.board = board_with(&[(0, 0), (3, 0)]);
        game.turn = 0;
        game.roll = 3;
        game.generate_options();
        let launch = Move::Step {
            from: Location::Track(0),
            to: Location::Track(3),
        };
        assert!(game.options.contains(&launch));
        game.play(launch);
        assert_eq!(game.board.track[3], Some(0));
        assert_eq!(game.board.track[18], Some(0));
    }

    #[test]
    fn full_turbo_chain_cannot_loop() {
        // Every turbo is full and nobody is on their last turbo, so the chain wraps
        // all the way round and Green, last in line, is knocked back to the pit.
        let mut board = board_with(&[(3, 2), (18, 3), (33, 0), (48, 1), (10, 0)]);
        board.move_car(0, Location::Track(10), Location::Track(18));
        assert_eq!(board.track[18], Some(0));
        assert_eq!(board.track[33], Some(3));
        assert_eq!(board.track[48], Some(0));
        assert_eq!(board.track[3], Some(1));
        assert_eq!(board.pit, [2, 3, 4, 3]);
    }

    #[test]
    fn split_skips_car_wiped_by_first_half() {
        // Red at 6 moving 5 hits Yellow's slick (11..=16) and wipes out Red's own car at 14.
        let mut game = Game::new();
        game.board = board_with(&[(6, 0), (14, 0)]);
        game.turn = 0;
        game.roll = 8;
        game.generate_options();
        assert!(!game.options.iter().any(|m| matches!(
            m,
            Move::Split {
                first: (Location::Track(6), Location::Track(11)),
                ..
            }
        )));
    }

    #[test]
    fn explains_moves_and_their_effects() {
        let mut game = Game::new();
        game.turn = 1;
        game.board = board_with(&[(50, 1), (57, 0), (0, 1)]);
        let slide = Move::Step {
            from: Location::Track(50),
            to: Location::Track(56),
        };
        assert_eq!(
            game.explain(&slide),
            "Move your car on Tile 50 forward 6 spaces to Tile 56. It hits Red's oil slick and \
             slides to Tile 1, wiping out every car on it. Sends 1 Red car back to pit row. \
             1 of your own cars goes back to pit row."
        );

        game.turn = 0;
        game.board = board_with(&[(2, 0)]);
        let back = Move::Step {
            from: Location::Track(2),
            to: Location::Track(53),
        };
        assert_eq!(
            game.explain(&back),
            "Move your car on Tile 2 back 9 spaces to Tile 53."
        );

        game.board = board_with(&[(18, 1)]);
        assert_eq!(
            game.explain(&Move::Pinch { tile: 18 }),
            "Bring a car out of pit row and pinch Yellow's car on Tile 18. \
             Sends 1 Yellow car back to pit row."
        );
    }
}
