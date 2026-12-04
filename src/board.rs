use crate::game::{
    Board, ENTRANCES, LANE_LEN, Location, PLAYERS, START_TILES, TRACK_LEN, TURBOS, slick_tiles,
};
use crate::{LEXEND, PLAYER_COLORS};
use iced::alignment;
use iced::border::Radius;
use iced::mouse::Cursor;
use iced::widget::canvas::{Frame, Geometry, LineCap, LineJoin, Path, Program, Stroke, Text};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};

/// The board is laid out on a 16x16 grid of cells.
const GRID: usize = 16;
const EDGE: usize = GRID - 1;

const BORDER: Color = Color::WHITE;
const TILE_NUMBER: Color = Color::WHITE;
const SOURCE_RING: Color = Color::WHITE;
const TURBO: Color = Color::WHITE;

/// Top-left cell of each player's 2x2 pit.
const PIT_ORIGINS: [(i32, i32); PLAYERS] = [(5, 5), (9, 5), (9, 9), (5, 9)];
/// Direction each player's finale lane runs from its entrance.
const LANE_DIRS: [(i32, i32); PLAYERS] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
/// Shift of each endzone's top-left cell so the 2x2 block sits at the end of its lane.
const ENDZONE_SHIFT: [(i32, i32); PLAYERS] = [(0, 0), (-1, 0), (-1, -1), (0, -1)];
const BLOCK_2X2: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
/// The outer corner of each cell in a 2x2 block, in [`BLOCK_2X2`] order.
const BLOCK_CORNERS: [Corner; 4] = [
    Corner::TopLeft,
    Corner::TopRight,
    Corner::BottomLeft,
    Corner::BottomRight,
];
/// The board corner each start tile sits in, in player order.
const START_CORNERS: [Corner; PLAYERS] = [
    Corner::TopLeft,
    Corner::TopRight,
    Corner::BottomRight,
    Corner::BottomLeft,
];
/// How rounded the outer corners of the board and the 2x2 blocks are, as a fraction of a cell.
const CORNER_RADIUS: f32 = 0.3;

#[derive(Debug, Clone, Copy)]
enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

type Cell = (i32, i32);

fn track_cell(tile: usize) -> Cell {
    let (side, i) = ((tile / EDGE) as i32, (tile % EDGE) as i32);
    let edge = EDGE as i32;
    match side {
        0 => (i, 0),
        1 => (edge, i),
        2 => (edge - i, edge),
        _ => (0, edge - i),
    }
}

/// Direction of travel along the track at `tile`.
fn track_dir(tile: usize) -> Cell {
    match tile / EDGE {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        _ => (0, -1),
    }
}

fn offset((x, y): Cell, (dx, dy): Cell, n: i32) -> Cell {
    (x + dx * n, y + dy * n)
}

/// Cell of the `i`th spot in `player`'s pit.
fn pit_cell(player: usize, i: usize) -> Cell {
    offset(PIT_ORIGINS[player], BLOCK_2X2[i], 1)
}

/// Cell of spot `i` in `player`'s finale lane.
fn lane_cell(player: usize, i: usize) -> Cell {
    let entrance = track_cell(ENTRANCES[player] as usize);
    offset(entrance, LANE_DIRS[player], i as i32 + 1)
}

/// Cell of the `i`th spot in `player`'s endzone.
fn endzone_cell(player: usize, i: usize) -> Cell {
    let past_lane = lane_cell(player, LANE_LEN as usize);
    offset(offset(past_lane, ENDZONE_SHIFT[player], 1), BLOCK_2X2[i], 1)
}

/// A move to preview: the cars it picks up and where they come to rest.
pub struct Highlight {
    pub player: u8,
    pub from: Vec<Location>,
    pub to: Vec<Location>,
}

/// The rounded, translucent stroke used for board features like slicks and turbos.
fn soft_stroke(color: Color, width: f32) -> Stroke<'static> {
    Stroke::default()
        .with_color(color)
        .with_width(width)
        .with_line_cap(LineCap::Round)
        .with_line_join(LineJoin::Round)
}

pub struct BoardCanvas {
    pub board: Board,
    pub highlight: Option<Highlight>,
}

impl BoardCanvas {
    /// The cell a car at `loc` is drawn in. `nth` picks among identical spots:
    /// for the pit, how many cars have already left it; for the endzone, how
    /// many cars are already headed in.
    fn cell_of(&self, player: usize, loc: Location, nth: usize) -> Cell {
        match loc {
            // Pit cars fill from the first cell, so the last drawn one leaves first.
            Location::Pit => pit_cell(
                player,
                (self.board.pit[player] as usize).saturating_sub(1 + nth),
            ),
            Location::Track(t) => track_cell(t as usize),
            Location::Finale(i) => lane_cell(player, i as usize),
            Location::Endzone => {
                endzone_cell(player, (self.board.endzone[player] as usize + nth).min(3))
            }
        }
    }

    fn draw_highlight(&self, p: &mut Painter, h: &Highlight) {
        let player = h.player as usize;
        let color = PLAYER_COLORS[player];
        for (n, &loc) in h.from.iter().enumerate() {
            p.ring(self.cell_of(player, loc, n), SOURCE_RING);
        }
        let mut into_endzone = 0;
        for &loc in &h.to {
            let c = self.cell_of(player, loc, into_endzone);
            into_endzone += usize::from(loc == Location::Endzone);
            p.ghost(c, color);
        }
    }
}

struct Painter {
    frame: Frame,
    origin: Point,
    cell: f32,
}

impl Painter {
    fn top_left(&self, (x, y): Cell) -> Point {
        Point::new(
            self.origin.x + x as f32 * self.cell,
            self.origin.y + y as f32 * self.cell,
        )
    }

    fn center(&self, c: Cell) -> Point {
        let p = self.top_left(c);
        Point::new(p.x + self.cell / 2.0, p.y + self.cell / 2.0)
    }

    fn tile(&mut self, c: Cell, fill: Color, border: Color) {
        self.rounded_tile(c, fill, border, None);
    }

    /// A tile with one corner rounded, for the outside corners of the board and blocks.
    fn rounded_tile(&mut self, c: Cell, fill: Color, border: Color, corner: Option<Corner>) {
        let r = self.cell * CORNER_RADIUS;
        let mut radius = Radius::default();
        match corner {
            Some(Corner::TopLeft) => radius.top_left = r,
            Some(Corner::TopRight) => radius.top_right = r,
            Some(Corner::BottomRight) => radius.bottom_right = r,
            Some(Corner::BottomLeft) => radius.bottom_left = r,
            None => {}
        }
        let rect =
            Path::rounded_rectangle(self.top_left(c), Size::new(self.cell, self.cell), radius);
        self.frame.fill(&rect, fill);
        self.frame
            .stroke(&rect, Stroke::default().with_color(border).with_width(1.5));
    }

    /// A thick translucent strip through the centers of `cells`.
    fn strip(&mut self, cells: &[Cell], color: Color) {
        let points: Vec<Point> = cells.iter().map(|&c| self.center(c)).collect();
        let path = Path::new(|b| {
            b.move_to(points[0]);
            for &pt in &points[1..] {
                b.line_to(pt);
            }
        });
        self.frame
            .stroke(&path, soft_stroke(color, self.cell * 0.45));
    }

    /// A thick translucent chevron pointing along `(dx, dy)`, in the same style as the slicks.
    fn chevron(&mut self, c: Cell, (dx, dy): Cell, color: Color) {
        let center = self.center(c);
        let (dx, dy) = (dx as f32 * self.cell, dy as f32 * self.cell);
        let at = |along: f32, across: f32| {
            Point::new(
                center.x + dx * along - dy * across,
                center.y + dy * along + dx * across,
            )
        };
        let path = Path::new(|b| {
            b.move_to(at(-0.22, -0.28));
            b.line_to(at(0.22, 0.0));
            b.line_to(at(-0.22, 0.28));
        });
        self.frame
            .stroke(&path, soft_stroke(color, self.cell * 0.2));
    }

    /// An outline around a car that the hovered move picks up.
    fn ring(&mut self, c: Cell, color: Color) {
        let circle = Path::circle(self.center(c), self.cell * 0.45);
        self.frame.stroke(
            &circle,
            Stroke::default()
                .with_color(color)
                .with_width(self.cell * 0.08),
        );
    }

    /// A see-through car where the hovered move will leave one.
    fn ghost(&mut self, c: Cell, color: Color) {
        let circle = Path::circle(self.center(c), self.cell * 0.35);
        self.frame.fill(&circle, Color { a: 0.45, ..color });
        self.frame.stroke(
            &circle,
            Stroke::default()
                .with_color(color)
                .with_width(self.cell * 0.06),
        );
    }

    fn car(&mut self, c: Cell, color: Color) {
        let circle = Path::circle(self.center(c), self.cell * 0.35);
        self.frame.fill(&circle, color);
    }

    fn label(&mut self, c: Cell, content: String, color: Color, scale: f32) {
        self.frame.fill_text(Text {
            content,
            position: self.center(c),
            color,
            size: (self.cell * scale).into(),
            font: LEXEND,
            align_x: alignment::Horizontal::Center.into(),
            align_y: alignment::Vertical::Center,
            ..Default::default()
        });
    }
}

impl<Message> Program<Message> for BoardCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill(&Path::rectangle(Point::ORIGIN, bounds.size()), Color::BLACK);

        let size = bounds.width.min(bounds.height) * 0.90;
        let mut p = Painter {
            frame,
            origin: Point::new((bounds.width - size) / 2.0, (bounds.height - size) / 2.0),
            cell: size / GRID as f32,
        };

        for tile in 0..TRACK_LEN {
            let c = track_cell(tile);
            match START_TILES.iter().position(|&s| s as usize == tile) {
                Some(owner) => p.rounded_tile(
                    c,
                    Color {
                        a: 0.7,
                        ..PLAYER_COLORS[owner]
                    },
                    BORDER,
                    Some(START_CORNERS[owner]),
                ),
                None => p.tile(c, Color::BLACK, BORDER),
            }
        }

        for (owner, color) in PLAYER_COLORS.iter().enumerate() {
            let cells: Vec<Cell> = slick_tiles(owner).map(|t| track_cell(t as usize)).collect();
            p.strip(&cells, Color { a: 0.45, ..*color });
        }
        for &turbo in &TURBOS {
            p.chevron(track_cell(turbo as usize), track_dir(turbo as usize), TURBO);
        }

        for tile in 0..TRACK_LEN {
            let c = track_cell(tile);
            match self.board.track[tile] {
                Some(car) => p.car(c, PLAYER_COLORS[car as usize]),
                // Start and turbo tiles carry a marking instead of a number.
                None if !START_TILES.contains(&(tile as u8)) && !TURBOS.contains(&(tile as u8)) => {
                    p.label(c, tile.to_string(), TILE_NUMBER, 0.38)
                }
                None => {}
            }
        }

        for (player, &color) in PLAYER_COLORS.iter().enumerate() {
            let faded = Color { a: 0.4, ..color };

            for (i, &corner) in BLOCK_CORNERS.iter().enumerate() {
                let c = pit_cell(player, i);
                p.rounded_tile(c, faded, color, Some(corner));
                if i < self.board.pit[player] as usize {
                    p.car(c, color);
                }
            }

            for i in 0..LANE_LEN as usize {
                let c = lane_cell(player, i);
                p.tile(c, Color::BLACK, color);
                if self.board.finale[player][i] {
                    p.car(c, color);
                } else {
                    p.label(c, i.to_string(), Color { a: 0.8, ..color }, 0.42);
                }
            }

            // The endzone cell the lane runs into stays square so it lines up with the lane.
            let lane_end = lane_cell(player, LANE_LEN as usize);
            for (i, &corner) in BLOCK_CORNERS.iter().enumerate() {
                let c = endzone_cell(player, i);
                p.rounded_tile(c, faded, color, (c != lane_end).then_some(corner));
                if i < self.board.endzone[player] as usize {
                    p.car(c, color);
                }
            }
        }

        if let Some(h) = &self.highlight {
            self.draw_highlight(&mut p, h);
        }

        vec![p.frame.into_geometry()]
    }
}
