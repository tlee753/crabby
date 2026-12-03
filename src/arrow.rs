use iced::mouse::Cursor;
use iced::widget::canvas::{Frame, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Theme};

/// A right-pointing arrow drawn as vector lines, for use inline with text.
/// Lexend has no arrow glyphs, and emoji arrows are hard to read on the
/// coloured sidebar.
pub struct Arrow {
    pub color: Color,
}

impl<Message> Program<Message> for Arrow {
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
        let (w, h) = (bounds.width, bounds.height);
        let mid = h / 2.0;
        let (left, right) = (w * 0.15, w * 0.85);
        let head = h * 0.28;

        let path = Path::new(|b| {
            b.move_to(Point::new(left, mid));
            b.line_to(Point::new(right, mid));
            b.move_to(Point::new(right - head, mid - head));
            b.line_to(Point::new(right, mid));
            b.line_to(Point::new(right - head, mid + head));
        });
        frame.stroke(
            &path,
            Stroke::default()
                .with_color(self.color)
                .with_width((h * 0.12).max(2.0))
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        );
        vec![frame.into_geometry()]
    }
}
