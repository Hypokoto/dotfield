use std::time::Instant;

use smithay_client_toolkit::compositor::FrameCallbackData;
use wayland_client::Proxy;

use crate::frame;
use crate::graphics::{Gpu, Renderer};
use crate::timing::{self, Timing};

use super::surface::OpenWindow;

impl OpenWindow {
    // one frame: run the view, send its settings, draw it and show it
    pub fn redraw(&mut self) {
        let started = Instant::now();
        let (initial_width, initial_height) = self.phase.size();

        let (content, reads) = frame::run_view(
            || self.view.run(),
            initial_width,
            initial_height,
            self.scale_factor,
        );

        // a later change to one of these services draws this window again
        self.reads = reads;

        let viewed = Instant::now();

        let name = content.name();

        self.update_surface(&content);

        let super::surface::WindowPhase::Visible { width, height } = self.phase else {
            return;
        };

        let (root, on_key) = content.into_parts();

        // a window without a child has nothing to show, which is a mistake but not a crash
        let Some(root) = root else {
            eprintln!("amane: {name} has no child to draw, see child()");

            return;
        };

        let frame = frame::build(root.as_ref(), width, height, self.scale, self.scale_factor);

        // some widgets read services while drawing
        self.reads.extend(frame.reads);

        // the handlers are rebuilt with the view, so each frame replaces the last frame's
        self.pointer.set_targets(frame.targets);

        self.on_key = on_key;

        /*
         * an animation that has not arrived yet needs the next frame too; asking
         * in the same commit as this frame gets the answer on the next refresh,
         * a hidden window never gets here so it waits until it shows again
         */
        if frame.moving {
            self.ask_for_frame();
        }

        let drawn = Instant::now();

        let presented = self.present(frame.renderer);

        if presented {
            static FIRST_PRESENT: std::sync::Once = std::sync::Once::new();
            FIRST_PRESENT.call_once(|| timing::startup("first_present"));
        }

        let timing = Timing {
            started,
            viewed,
            drawn,
            presented: Instant::now(),
        };

        timing::log(name, width, height, self.last_frame, &timing);

        self.last_frame = Some(started);

        // a skipped frame commits nothing, so the request goes out on its own
        if !presented && frame.moving {
            self.role.commit();
        }
    }

    pub fn request_frame(&mut self) {
        /*
         * a hidden or unconfigured window gets no frame callbacks,
         * so the view runs right away to see if the window should show
         */
        if !self.phase.is_visible() {
            self.redraw();

            return;
        }

        // changes that land before the next frame all draw together in it
        if self.frame_requested {
            return;
        }

        // On epoll wakeup when parked at 0 Hz, commit immediately without waiting
        // for an extra compositor vsync cycle. If the frame is moving (transition animation),
        // redraw() will internally call ask_for_frame().
        self.redraw();
    }

    // the compositor answers once, when the next frame is due
    fn ask_for_frame(&mut self) {
        if self.frame_requested {
            return;
        }

        self.frame_requested = true;

        let surface = self.role.wl_surface();

        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
    }

    /*
     * false when the gpu skipped the frame, so nothing was committed; the window
     * is measured in logical pixels, the buffer in real ones, and the scale goes
     * out with the commit that presenting the frame makes
     */
    fn present(&mut self, renderer: Renderer) -> bool {
        let (width, height) = self.phase.size();
        let (buffer_width, buffer_height) = match &self.fractional {
            // a buffer at the exact scale, shown back at the window's size
            Some(fractional) => {
                fractional
                    .viewport
                    .set_destination(width as i32, height as i32);

                (
                    to_real_pixels(width, self.scale),
                    to_real_pixels(height, self.scale),
                )
            }

            None => {
                self.role.wl_surface().set_buffer_scale(self.scale as i32);

                (width * self.scale as u32, height * self.scale as u32)
            }
        };

        let surface_ptr = self.role.wl_surface().id().as_ptr().cast();
        let gpu = self
            .gpu
            .get_or_insert_with(|| Gpu::new(self.display_ptr, surface_ptr));
        gpu.draw(renderer.finish(), buffer_width, buffer_height)
    }
}

// a logical size in real pixels at a fractional scale
fn to_real_pixels(size: u32, scale: f32) -> u32 {
    let pixels = size as f32 * scale;

    pixels.round() as u32
}
