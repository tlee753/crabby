use iced::mouse::Cursor;
use iced::widget::canvas::{Frame, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::{Color, Point, Rectangle, Renderer, Theme};

/// A right-pointing (or, if `backward`, left-pointing) arrow drawn as vector lines, for use inline with text.
/// Lexend has no arrow glyphs, and emoji arrows are hard to read on the
/// coloured sidebar.
pub struct Arrow {
    pub color: Color,
    pub backward: bool,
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
        // `tail` and `tip` are the x coordinates of the shaft's ends; the head
        // sits at `tip` and points away from `tail`.
        let (tail, tip) = if self.backward {
            (w * 0.85, w * 0.15)
        } else {
            (w * 0.15, w * 0.85)
        };
        let head = (h * 0.28).copysign(tip - tail);

        let path = Path::new(|b| {
            b.move_to(Point::new(tail, mid));
            b.line_to(Point::new(tip, mid));
            b.move_to(Point::new(tip - head, mid - head.abs()));
            b.line_to(Point::new(tip, mid));
            b.line_to(Point::new(tip - head, mid + head.abs()));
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
