use std::collections::HashSet;

use wayland_client::protocol::{wl_output::WlOutput, wl_surface::WlSurface};

use crate::input::Pointer;
use crate::{LayerWindow, OutputTarget, Service, changes, frame};

use super::{
    WaylandState,
    layer::{self, Settings},
    surface::{Content, OpenWindow, Role, View},
};

impl WaylandState {
    pub fn open(&mut self, view: View, output: Option<WlOutput>) {
        let output = match output {
            Some(o) => Some(o),
            None => match self.current_focused_output() {
                Some(o) => Some(o),
                None => {
                    // Compositor has no active outputs (e.g. DPMS monitor power off or sleep).
                    // Cannot create layer surfaces on Niri without an output.
                    return;
                }
            },
        };

        let surface = self.compositor.create_surface(&self.qh);

        /*
         * later views can change the settings, each redraw compares them with the
         * last ones; a window that starts hidden never gets a configure, so it never
         * draws, and what its first view read is all that can wake it to show
         */
        let (content, reads) = frame::run_view(|| view.run(), 0, 0, self.scale_factor);

        // normal windows open in open_normal
        let Content::Layer(window) = content else {
            unreachable!("only layer views open as layer windows");
        };

        let settings = Settings::from(&window);

        let layer_surface = layer::create(
            &self.layer_shell,
            surface,
            output.as_ref(),
            &self.qh,
            &settings,
            self.scale_factor,
        );

        let role = Role::Layer {
            surface: layer_surface,
            settings,
        };

        self.add(view, output, role);

        if let Some(window) = self.windows.last_mut() {
            window.reads = reads;
        }
    }

    // everything a window needs besides its surface is the same for layers and lock screens
    pub fn add(&mut self, view: View, output: Option<WlOutput>, role: Role) {
        // the gpu draws straight into the surface, so it gets libwayland's own pointers
        let display = self.connection.backend().display_ptr().cast();

        let fractional = self.make_fractional(role.wl_surface());

        let window = OpenWindow {
            view,

            output,

            input_region: None,

            phase: super::surface::WindowPhase::Unconfigured,

            scale: 1.0,

            scale_factor: self.scale_factor,

            frame_requested: false,
            last_frame: None,
            reads: HashSet::new(),

            pointer: Pointer::default(),
            on_key: None,

            display_ptr: display,
            gpu: None,

            fractional,

            role,

            compositor: self.compositor.wl_compositor().clone(),

            qh: self.qh.clone(),
        };

        self.windows.push(window);
    }

    // wayland events name the surface they are about, this finds its window
    pub fn window(&mut self, surface: &WlSurface) -> Option<&mut OpenWindow> {
        self.windows
            .iter_mut()
            .find(|window| window.role.wl_surface() == surface)
    }

    // a service or handler may have changed what any of the windows shows
    pub fn request_frames(&mut self) {
        self.materialize_lazy_views(None);

        for window in &mut self.windows {
            window.request_frame();
        }

        self.reclaim_hidden_plain_windows();
    }

    // input only changes the window it arrived in, besides the services it wrote
    pub fn request_frame_on(&mut self, surface: &WlSurface) {
        if let Some(window) = self.window(surface) {
            window.request_frame();
        }

        self.reclaim_hidden_plain_windows();
    }

    // only windows that read a service that changed draw again
    pub fn request_changed_frames(&mut self) {
        let Some(changed) = changes::take() else {
            self.request_frames();

            return;
        };

        self.materialize_lazy_views(Some(&changed));

        for window in &mut self.windows {
            if window.reads.is_disjoint(&changed) {
                continue;
            }

            window.request_frame();
        }

        self.reclaim_hidden_plain_windows();
    }

    pub fn close(&mut self, surface: &WlSurface) {
        let closed_window = self
            .windows
            .iter()
            .find(|w| w.role.wl_surface() == surface)
            .map(|w| (w.view.clone(), w.reads.clone()));

        self.windows
            .retain(|window| window.role.wl_surface() != surface);

        // If a plain layer window was closed by the compositor (e.g. output renegotiation/sleep),
        // only recreate it if it is currently visible; otherwise return it to lazy_plain_views.
        if let Some((View::Plain { id, view }, reads)) = closed_window {
            let (layer_win, next_reads) = frame::run_view(view, 0, 0, self.scale_factor);

            if !layer_win.visible {
                self.lazy_plain_views.push(super::LazyPlainView {
                    id,
                    view,
                    reads: if next_reads.is_empty() {
                        reads
                    } else {
                        next_reads
                    },
                });
            } else {
                let now = std::time::Instant::now();
                let should_recreate = match self.recreate_attempts.get_mut(&id) {
                    Some((last_time, failures)) => {
                        let elapsed = now.duration_since(*last_time);
                        if elapsed < std::time::Duration::from_millis(1500) {
                            *failures += 1;
                            *last_time = now;
                            if *failures >= 3 {
                                eprintln!(
                                    "amane: view {id} closed {failures} times rapidly; suppressing recreation loop"
                                );
                                false
                            } else {
                                true
                            }
                        } else {
                            *failures = 0;
                            *last_time = now;
                            true
                        }
                    }
                    None => {
                        self.recreate_attempts.insert(id, (now, 0));
                        true
                    }
                };

                if should_recreate {
                    if let Some(output) = self.current_focused_output() {
                        self.open(View::Plain { id, view }, Some(output));
                    } else {
                        self.lazy_plain_views.push(super::LazyPlainView {
                            id,
                            view,
                            reads: next_reads,
                        });
                    }
                }
            }
        }

        // windows made per monitor or plain views come back when a monitor is plugged in again.
        // A shell daemon with IPC also keeps running.
        if self.windows.is_empty()
            && self.per_monitor.is_empty()
            && self.lazy_plain_views.is_empty()
            && !self.has_ipc
        {
            self.running = false;
        }

        // free the memory the closed windows held, instead of waiting for the next trim pass
        #[cfg(target_env = "gnu")]
        crate::allocator::trim_once();
    }

    fn materialize_lazy_views(&mut self, changed: Option<&HashSet<std::any::TypeId>>) {
        let Some(active) = self.current_focused_output() else {
            return;
        };

        let mut to_open = Vec::new();
        let mut remaining = Vec::with_capacity(self.lazy_plain_views.len());

        for mut lazy in std::mem::take(&mut self.lazy_plain_views) {
            let should_check = changed.is_none_or(|c| !lazy.reads.is_disjoint(c));
            if should_check {
                let (window, reads) = frame::run_view(|| (lazy.view)(), 0, 0, self.scale_factor);
                lazy.reads = reads;
                if window.visible {
                    to_open.push((lazy.id, lazy.view));
                    continue;
                }
            }
            remaining.push(lazy);
        }

        self.lazy_plain_views = remaining;

        for (id, view) in to_open {
            self.open(View::Plain { id, view }, Some(active.clone()));
        }
    }

    fn reclaim_hidden_plain_windows(&mut self) {
        let mut reclaimed = false;
        let mut idx = 0;
        while idx < self.windows.len() {
            let is_hidden_plain = matches!(self.windows[idx].view, View::Plain { .. })
                && self.windows[idx].phase.is_hidden();
            if is_hidden_plain {
                let window = self.windows.swap_remove(idx);
                if let View::Plain { id, view } = window.view {
                    self.lazy_plain_views.push(super::LazyPlainView {
                        id,
                        view,
                        reads: window.reads,
                    });
                }
                reclaimed = true;
            } else {
                idx += 1;
            }
        }

        if reclaimed {
            #[cfg(target_env = "gnu")]
            crate::allocator::trim_once();
        }
    }

    /// Materializes any lazy plain layer views that are currently visible on the active output.
    pub fn ensure_plain_windows(&mut self) {
        self.materialize_lazy_views(None);
    }

    /// Returns the currently active output for placing overlays:
    /// 1. The output corresponding to the compositor's currently focused workspace (fast cached lookup).
    /// 2. The output tracked from recent pointer/keyboard interaction on an Amane window.
    /// 3. The output actively focused by the Wayland compositor via IPC query.
    /// 4. If neither is available, falls back to the first available output.
    pub fn current_focused_output(&self) -> Option<WlOutput> {
        let mut outputs = self.output.outputs();
        let first = outputs.next()?;
        if outputs.next().is_none() {
            return Some(first);
        }

        // 1. Authoritative compositor query for active/focused monitor
        if let Some(matched) = crate::compositor::focused_output().and_then(|comp_output| {
            self.output.outputs().find(|out| {
                self.output.info(out).and_then(|i| i.name).as_deref() == Some(&comp_output)
            })
        }) {
            return Some(matched);
        }

        // 2. Output corresponding to the compositor's currently focused workspace
        let focused_ws_output = crate::Workspaces::read()
            .list()
            .iter()
            .find(|ws| ws.focused())
            .and_then(|ws| ws.output().map(String::from));

        if let Some(matched) = focused_ws_output.and_then(|ws_name| {
            self.output
                .outputs()
                .find(|out| self.output.info(out).and_then(|i| i.name).as_deref() == Some(&ws_name))
        }) {
            return Some(matched);
        }

        // 3. Tracked output from recent pointer or keyboard interaction on an Amane window
        if let Some(focused) = self
            .focused_output
            .as_ref()
            .filter(|f| self.output.outputs().any(|o| &o == *f))
        {
            return Some(focused.clone());
        }

        // 4. Fallback to first available output
        self.output.outputs().next()
    }

    // Move any layer overlay requesting OutputTarget::Active that is visible but on the wrong output
    // to the active output, so overlays appear on the external display when it has focus.
    pub fn relocate_plain_overlays(&mut self) {
        self.ensure_plain_windows();

        let has_active_visible = self.windows.iter().any(|w| {
            if let View::Plain { view, .. } = w.view {
                let cur = (view)();
                cur.visible && matches!(cur.target_output, OutputTarget::Active)
            } else {
                false
            }
        });

        if !has_active_visible {
            return;
        }

        let Some(active) = self.current_focused_output() else {
            return;
        };

        type PlainMoveTarget = (usize, fn() -> LayerWindow, WlOutput);

        // collect plain windows that are visible and on a different output than targeted
        let to_move: Vec<PlainMoveTarget> = self
            .windows
            .iter()
            .filter_map(|w| {
                let View::Plain { id, view } = w.view else {
                    return None;
                };
                let cur = (view)();
                if !cur.visible {
                    return None;
                }

                let target_output = match cur.target_output {
                    OutputTarget::Active => active.clone(),
                    OutputTarget::Named(name) => self.output.outputs().find(|out| {
                        self.output.info(out).and_then(|i| i.name) == Some(name.to_string())
                    })?,
                    OutputTarget::Default => return None,
                };

                // Target output already matches: nothing to do
                if w.output.as_ref() == Some(&target_output) {
                    return None;
                }

                Some((id, view, target_output))
            })
            .collect();

        for (id, view, target) in to_move {
            // Unmap old surface cleanly from previous display before dropping
            if let Some(w) = self.windows.iter_mut().find(|w| {
                if let View::Plain { id: wid, .. } = w.view {
                    wid == id
                } else {
                    false
                }
            }) {
                w.hide();
            }

            // drop the window on the wrong output
            self.windows.retain(|w| {
                if let View::Plain { id: wid, .. } = w.view {
                    wid != id
                } else {
                    true
                }
            });
            // reopen on the target output
            self.open(View::Plain { id, view }, Some(target));
        }
    }
}
