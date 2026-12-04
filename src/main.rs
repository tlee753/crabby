#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arrow;
mod board;
mod game;

use arrow::Arrow;
use board::{BoardCanvas, Highlight};
use game::{BACK_ICON, Game, MOVE_ICON, Move, PLAYER_NAMES, PLAYERS};
use iced::font::Family;
use iced::widget::{
    Canvas, Column, button, column, container, mouse_area, responsive, row, scrollable, text,
};
use iced::{Background, Color, Element, Font, Length, Settings, Size, Task, window};
use std::time::Duration;

pub const LEXEND: Font = Font {
    family: Family::Name("Lexend"),
    ..Font::DEFAULT
};

pub const PLAYER_COLORS: [Color; PLAYERS] = [
    Color::from_rgb(0.9, 0.3, 0.3),  // Red
    Color::from_rgb(0.95, 0.8, 0.2), // Yellow
    Color::from_rgb(0.3, 0.8, 0.3),  // Green
    Color::from_rgb(0.3, 0.6, 0.9),  // Blue
];

const AI_DELAY: Duration = Duration::from_millis(300);
/// Base text size; headings are scaled up from it.
const TEXT_SIZE: f32 = 20.0;
const HEADING_SIZE: f32 = TEXT_SIZE * 1.4;
/// Text on the player-coloured buttons.
const BUTTON_TEXT: Color = Color::BLACK;
/// The sidebar takes whatever width the square board doesn't need, within these
/// bounds; below the minimum, the board shrinks instead.
const SIDEBAR_MIN_WIDTH: f32 = 320.0;
const SIDEBAR_MAX_WIDTH: f32 = 560.0;
/// Height of the move description box, so the option list below it never shifts.
const DESCRIPTION_HEIGHT: f32 = 190.0;

#[derive(Debug, Clone)]
enum Message {
    Play(Move),
    Pass,
    AiTick,
    NewGame,
    /// The cursor entered (`Some`) or left (`None`) the option button at this index.
    Hover(Option<usize>),
}

struct App {
    game: Game,
    /// Index into `game.options` of the button under the cursor.
    hovered: Option<usize>,
}

pub fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title("Crabby")
        .settings(Settings {
            default_text_size: TEXT_SIZE.into(),
            ..Default::default()
        })
        .font(include_bytes!("lexend.ttf"))
        .default_font(LEXEND)
        .window(window::Settings {
            maximized: true,
            ..Default::default()
        })
        .run()
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let app = Self {
            game: Game::new(),
            hovered: None,
        };
        let task = app.schedule_ai();
        (app, task)
    }

    fn schedule_ai(&self) -> Task<Message> {
        if self.game.current_is_ai() {
            Task::perform(async { std::thread::sleep(AI_DELAY) }, |_| Message::AiTick)
        } else {
            Task::none()
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let human_turn = !self.game.current_is_ai();
        match message {
            Message::Play(m) if human_turn => self.game.play(m),
            Message::Pass if human_turn => self.game.pass(),
            Message::AiTick if !human_turn => match self.game.ai_choice() {
                Some(m) => self.game.play(m),
                None => self.game.pass(),
            },
            Message::NewGame => self.game = Game::new(),
            Message::Hover(i) => {
                self.hovered = i;
                return Task::none();
            }
            // Stale input (e.g. a click during the AI's turn): ignore it and
            // don't schedule another AI tick.
            _ => return Task::none(),
        }
        // The option buttons disappear while the AI plays, so they never get
        // their exit event. A bonus roll keeps the same buttons under the cursor.
        if !self.game.has_human_options() {
            self.hovered = None;
        }
        self.schedule_ai()
    }

    /// The option under the cursor, if a human is choosing.
    fn hovered_move(&self) -> Option<&Move> {
        self.hovered
            .filter(|_| self.game.has_human_options())
            .and_then(|i| self.game.options.get(i))
    }

    /// The colour of everything on the sidebar: the current player's, or the winner's.
    fn accent(&self) -> Color {
        PLAYER_COLORS[self.game.winner.unwrap_or(self.game.turn) as usize]
    }

    /// A centred line of large text at the top of the sidebar.
    fn heading(&self, content: String) -> Element<'_, Message> {
        text(content)
            .size(HEADING_SIZE)
            .color(self.accent())
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .into()
    }

    /// A button filled with the player colour.
    /// Any [`MOVE_ICON`] or [`BACK_ICON`] in `label` is drawn as a vector arrow.
    fn player_button(&self, label: String, msg: Message) -> Element<'_, Message> {
        let color = self.accent();
        let mut content = row![].spacing(6).align_y(iced::Alignment::Center);
        let mut rest = label.as_str();
        loop {
            let next = [(MOVE_ICON, false), (BACK_ICON, true)]
                .into_iter()
                .filter_map(|(icon, backward)| rest.find(icon).map(|i| (i, icon, backward)))
                .min_by_key(|&(i, ..)| i);
            let part = next.map_or(rest, |(i, ..)| &rest[..i]).trim();
            if !part.is_empty() {
                content = content.push(text(part.to_string()));
            }
            let Some((i, icon, backward)) = next else {
                break;
            };
            content = content.push(
                Canvas::new(Arrow {
                    color: BUTTON_TEXT,
                    backward,
                })
                .width(Length::Fixed(TEXT_SIZE * 1.3))
                .height(Length::Fixed(TEXT_SIZE)),
            );
            rest = &rest[i + icon.len()..];
        }
        button(content.wrap())
            .on_press(msg)
            .padding(14)
            .width(Length::Fill)
            .style(move |_theme, status| {
                let alpha = match status {
                    button::Status::Hovered => 0.85,
                    button::Status::Pressed => 0.7,
                    _ => 1.0,
                };
                button::Style {
                    background: Some(Background::Color(Color { a: alpha, ..color })),
                    text_color: BUTTON_TEXT,
                    border: iced::Border {
                        radius: 10.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .into()
    }

    fn view(&self) -> Element<'_, Message> {
        responsive(move |size| self.layout(size)).into()
    }

    fn layout(&self, size: Size) -> Element<'_, Message> {
        let game = &self.game;
        let name = PLAYER_NAMES[game.turn as usize];
        let color = self.accent();
        let soft = Color { a: 0.8, ..color };

        let header = self.heading(format!("Round {}", game.round));

        let body: Element<'_, Message> = if let Some(winner) = game.winner {
            column![
                self.heading(format!("{} wins!", PLAYER_NAMES[winner as usize])),
                self.player_button("New Game".into(), Message::NewGame),
            ]
            .spacing(20)
            .into()
        } else {
            let ai_tag = if game.current_is_ai() { " [AI]" } else { "" };
            let options: Element<'_, Message> = if game.current_is_ai() {
                text("AI is thinking...").color(soft).into()
            } else if game.options.is_empty() {
                self.player_button("No Valid Moves - Pass".into(), Message::Pass)
            } else {
                scrollable(
                    Column::with_children(game.options.iter().enumerate().map(|(i, m)| {
                        mouse_area(self.player_button(game.describe(m), Message::Play(*m)))
                            .on_enter(Message::Hover(Some(i)))
                            // Re-sync after a bonus roll swaps the options under a still cursor.
                            .on_move(move |_| Message::Hover(Some(i)))
                            .on_exit(Message::Hover(None))
                            .into()
                    }))
                    .spacing(10),
                )
                .spacing(8)
                .into()
            };
            let description = self
                .hovered_move()
                .map_or_else(|| game.roll_rules(), |m| game.explain(m));
            let description = container(text(description).color(Color::WHITE))
                .padding(14)
                .width(Length::Fill)
                .height(Length::Fixed(DESCRIPTION_HEIGHT))
                .clip(true)
                .style(move |_| container::Style {
                    border: iced::Border {
                        color: Color { a: 0.5, ..color },
                        width: 1.0,
                        radius: 10.0.into(),
                    },
                    ..Default::default()
                });
            column![
                self.heading(format!("Turn: {name}{ai_tag}")),
                self.heading(format!("Dice Roll: {}", game.roll)),
                description,
                options,
            ]
            .spacing(20)
            .into()
        };

        let sidebar = container(column![header, body].spacing(20))
            .padding(20)
            .width(Length::Fixed(
                (size.width - size.height).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH),
            ))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::BLACK)),
                ..Default::default()
            });

        let highlight = self.hovered_move().map(|m| {
            let (from, to) = game.move_path(m);
            Highlight {
                player: game.turn,
                from,
                to,
            }
        });

        let board = Canvas::new(BoardCanvas {
            board: game.board,
            highlight,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        row![sidebar, board].into()
    }
}
