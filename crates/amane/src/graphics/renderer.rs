mod command;
mod effect;
mod shape;
mod text;

use super::{Area, Corners, Transform};

pub use command::Command;
pub use effect::VALUE_ROWS;

/*
 * collects what widgets draw as commands,
 * so no part of amane outside the gpu backend knows how drawing is done
 */
pub struct Renderer {
    commands: Vec<Command>,
    transform: Transform,
    clip_bounds: Option<Area>,
}

impl Renderer {
    pub fn new(scale: f32) -> Self {
        // widgets measure in logical pixels, the buffer in real ones
        let horizontal_scale = scale;
        let vertical_scale = scale;

        let transform = Transform::from_scale(horizontal_scale, vertical_scale);

        Self {
            commands: Vec::new(),
            transform,
            clip_bounds: None,
        }
    }

    pub fn finish(self) -> Vec<Command> {
        self.commands
    }

    pub fn group(&self) -> Self {
        Self {
            commands: Vec::new(),
            transform: self.transform,
            clip_bounds: self.clip_bounds,
        }
    }

    /// Creates a child group constrained to `area` for layout viewport culling.
    pub fn clipped_group(&self, area: Area) -> Self {
        let next_clip = match self.clip_bounds {
            Some(prev) => prev.intersect(area),
            None => area,
        };
        Self {
            commands: Vec::new(),
            transform: self.transform,
            clip_bounds: Some(next_clip),
        }
    }

    /// Returns true if `area` intersects the active clip bounds (with a 32px shadow margin).
    pub fn intersects_clip(&self, area: Area) -> bool {
        let Some(clip) = self.clip_bounds else {
            return true;
        };
        const MARGIN: f32 = 32.0;
        area.x + area.width >= clip.x - MARGIN
            && area.x <= clip.x + clip.width + MARGIN
            && area.y + area.height >= clip.y - MARGIN
            && area.y <= clip.y + clip.height + MARGIN
    }

    pub fn blend(&mut self, group: Renderer, opacity: f32) {
        // rendering an invisible object is a waste of resource
        if opacity <= 0.0 {
            return;
        }

        let cuts = group
            .commands
            .iter()
            .any(|command| matches!(command, Command::Cut { .. }));

        // a plain group draws the same inline, and only a separate group costs the gpu extra
        if opacity == 1.0 && !cuts {
            self.commands.extend(group.commands);

            return;
        }

        self.commands.push(Command::Group {
            commands: group.commands,
            opacity,
        });
    }

    // what the group drew only shows inside the rounded rectangle
    pub fn clip(&mut self, group: Renderer, area: Area, radius: Corners) {
        // an empty rectangle shows none of the group
        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::Clip {
            area,
            radius,
            transform: self.transform,
            commands: group.commands,
        });
    }

    // everything drawn inside goes through the local transform before the renderer's own
    pub fn transformed(&mut self, local: Transform, draw: impl FnOnce(&mut Renderer)) {
        let outer = self.transform;
        let outer_clip = if local == Transform::IDENTITY {
            None
        } else {
            self.clip_bounds.take()
        };

        self.transform = local.post_concat(outer);

        draw(self);

        self.transform = outer;
        if let Some(prev_clip) = outer_clip {
            self.clip_bounds = Some(prev_clip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::ScaleFactor;
    use crate::{Color, Parent, Rectangle};

    #[test]
    fn frames_combine_global_and_output_scales_in_drawing() {
        let root = Rectangle::new()
            .width(Parent)
            .height(Parent)
            .fill(Color::BLUE);
        let frame = crate::frame::build(&root, 300, 150, 1.25, ScaleFactor::new(1.5));
        let commands = frame.renderer.finish();
        let Command::Rectangle {
            area, transform, ..
        } = commands[0]
        else {
            panic!("expected a rectangle");
        };

        assert_eq!(area, Area::new(0.0, 0.0, 200.0, 100.0));
        assert_eq!(transform.map(area.width, area.height), (375.0, 187.5));
    }

    #[test]
    fn scroll_area_culls_offscreen_rows() {
        use crate::{Column, ScrollArea, Widget};

        fn count_rectangles(commands: &[Command]) -> usize {
            commands
                .iter()
                .map(|cmd| match cmd {
                    Command::Rectangle { .. } => 1,
                    Command::Clip { commands, .. } | Command::Group { commands, .. } => {
                        count_rectangles(commands)
                    }
                    _ => 0,
                })
                .sum()
        }

        let items: Vec<Box<dyn Widget>> = (0..20)
            .map(|_| {
                Box::new(Rectangle::new().width(200.0).height(50.0).fill(Color::RED))
                    as Box<dyn Widget>
            })
            .collect();
        let root = ScrollArea::new("test-cull-rows", Column::new(items))
            .width(Parent)
            .height(Parent);
        let frame = crate::frame::build(&root, 200, 100, 1.0, ScaleFactor::new(1.0));
        let commands = frame.renderer.finish();
        let rect_count = count_rectangles(&commands);

        assert!(
            (2..=4).contains(&rect_count),
            "expected only visible + shadow-margin rows to draw, got {rect_count}"
        );
    }

    #[test]
    fn scroll_area_nested_in_detail_column_starts_at_top() {
        use crate::{Column, Padding, ScrollArea, Widget};

        fn find_clip_and_inner_rects(commands: &[Command]) -> (Option<Area>, Vec<Area>) {
            let mut clip_area = None;
            let mut inner = Vec::new();
            for cmd in commands {
                match cmd {
                    Command::Clip { area, commands, .. } => {
                        clip_area = Some(*area);
                        for sub in commands {
                            if let Command::Rectangle { area: r, .. } = sub {
                                inner.push(*r);
                            }
                        }
                    }
                    Command::Group { commands, .. } => {
                        let (c, r) = find_clip_and_inner_rects(commands);
                        if c.is_some() {
                            clip_area = c;
                        }
                        inner.extend(r);
                    }
                    _ => {}
                }
            }
            (clip_area, inner)
        }

        let rows: Vec<Box<dyn Widget>> = [110.0, 138.0, 90.0, 72.0, 130.0]
            .into_iter()
            .map(|h| {
                Box::new(Rectangle::new().width(Parent).height(h).fill(Color::RED))
                    as Box<dyn Widget>
            })
            .collect();
        let detail_content = Column::new(rows).gap(12.0).width(Parent);
        let root = Rectangle::new()
            .width(710.0)
            .height(660.0)
            .padding(Padding {
                top: 18.0,
                right: 18.0,
                bottom: 18.0,
                left: 18.0,
            })
            .child(
                Column::new(vec![
                    Box::new(
                        Rectangle::new()
                            .width(Parent)
                            .height(28.0)
                            .fill(Color::BLUE),
                    ),
                    Box::new(
                        Rectangle::new()
                            .width(Parent)
                            .height(1.0)
                            .fill(Color::WHITE),
                    ),
                    Box::new(
                        ScrollArea::new(
                            "test-nested-detail",
                            Column::new(vec![Box::new(detail_content)]),
                        )
                        .width(Parent)
                        .height(Parent),
                    ),
                ])
                .gap(14.0)
                .width(Parent)
                .height(Parent),
            );
        let frame = crate::frame::build(&root, 710, 660, 1.0, ScaleFactor::new(1.0));
        let commands = frame.renderer.finish();
        let (clip_area, inner) = find_clip_and_inner_rects(&commands);
        let clip = clip_area.expect("expected Clip command from ScrollArea");
        assert!(!inner.is_empty(), "expected inner rectangles");
        assert!(
            (inner[0].y - clip.y).abs() < 0.01,
            "first inner rect y ({}) should match ScrollArea clip y ({})",
            inner[0].y,
            clip.y
        );
    }
}
