#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod board;
mod game;

use board::{BoardCanvas, Highlight};
use game::{Game, Move, PLAYER_NAMES, PLAYERS};
use iced::font::Family;
use iced::widget::{Canvas, Column, button, column, container, mouse_area, row, scrollable, text};
use iced::{Background, Color, Element, Font, Length, Task, window};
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
const DIM: Color = Color::from_rgb(0.7, 0.7, 0.7);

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

    fn player_button(&self, label: String, msg: Message) -> Element<'_, Message> {
        let color = PLAYER_COLORS[self.game.turn as usize];
        button(text(label))
            .on_press(msg)
            .padding(12)
            .width(Length::Fill)
            .style(move |_theme, status| {
                let alpha = match status {
                    button::Status::Hovered => 0.85,
                    button::Status::Pressed => 0.7,
                    _ => 1.0,
                };
                button::Style {
                    background: Some(Background::Color(Color { a: alpha, ..color })),
                    text_color: Color::BLACK,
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
        let game = &self.game;
        let color = PLAYER_COLORS[game.turn as usize];
        let name = PLAYER_NAMES[game.turn as usize];

        let header = column![
            text(format!("Round {}", game.round))
                .size(24)
                .color(Color::WHITE)
        ];

        let body: Element<'_, Message> = if let Some(winner) = game.winner {
            column![
                text(format!("{} wins!", PLAYER_NAMES[winner as usize]))
                    .size(28)
                    .color(PLAYER_COLORS[winner as usize]),
                self.player_button("New Game".into(), Message::NewGame),
            ]
            .spacing(20)
            .into()
        } else {
            let ai_tag = if game.current_is_ai() { " [AI]" } else { "" };
            let options: Element<'_, Message> = if game.current_is_ai() {
                text("AI is thinking...").color(DIM).into()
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
            column![
                text(format!("Turn: {name}{ai_tag}")).size(22).color(color),
                text(format!("Dice Roll: {}", game.roll))
                    .size(20)
                    .color(Color::WHITE),
                options,
            ]
            .spacing(20)
            .into()
        };

        let sidebar = container(column![header, body].spacing(20))
            .padding(20)
            .width(Length::Fixed(320.0))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.12, 0.12, 0.14))),
                ..Default::default()
            });

        let highlight = self
            .hovered
            .filter(|_| game.has_human_options())
            .and_then(|i| game.options.get(i))
            .map(|m| {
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
