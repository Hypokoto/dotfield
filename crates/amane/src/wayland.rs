mod compositor;
mod dropped;
mod keyboard;
mod layer;
mod lock;
mod normal;
mod output;
mod pointer;
mod redraw;
mod scale;
mod seat;
mod socket;
mod surface;
mod update;
mod wake;
mod windows;

use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use smithay_client_toolkit::{
    compositor::CompositorState,
    data_device_manager::{DataDeviceManagerState, data_device::DataDevice},
    delegate_dispatch2, delegate_registry,
    output::OutputState,
    reexports::{
        calloop::{EventLoop, LoopHandle},
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{SeatState, pointer::ThemedPointer},
    session_lock::{SessionLock, SessionLockState},
    shell::{wlr_layer::LayerShell, xdg::XdgShell},
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard::WlKeyboard, wl_output::WlOutput, wl_surface::WlSurface},
};

use crate::ipc::IpcHandlers;
use crate::scale::ScaleFactor;
use crate::window::NamedWindow;
use crate::{Cursor, LayerWindow, Monitor};

use surface::OpenWindow;

#[derive(Clone)]
struct LazyPlainView {
    id: usize,
    view: fn() -> LayerWindow,
    reads: std::collections::HashSet<std::any::TypeId>,
}

struct WaylandState {
    // every window has its own layer surface and gpu, and is dropped before the connection
    windows: Vec<OpenWindow>,

    // plain layer views that are currently hidden and have no Wayland surface or GPU allocated
    lazy_plain_views: Vec<LazyPlainView>,

    // Circuit breaker tracking recreation attempts: view_id -> (last_attempt_time, consecutive_failures)
    recreate_attempts: std::collections::HashMap<usize, (std::time::Instant, u32)>,

    // each of these gets a window on every monitor, including ones plugged in later
    per_monitor: Vec<fn(&Monitor) -> LayerWindow>,

    has_ipc: bool,

    scale_factor: ScaleFactor,

    // keys do not say which window they are for, so the window that has focus is kept
    keyboard_focus: Option<WlSurface>,

    // the output the focused window is on; overlays open here when they become visible
    focused_output: Option<WlOutput>,

    registry: RegistryState,
    output: OutputState,
    seat: SeatState,

    // kept so new windows can be made while the shell runs
    compositor: CompositorState,
    layer_shell: LayerShell,
    xdg_shell: XdgShell,
    shm: Shm,

    // both are needed for fractional scales like 1.25, none when the compositor lacks one
    fractional_scale: Option<WpFractionalScaleManagerV1>,
    viewporter: Option<WpViewporter>,

    /*
     * the lock screen's view, what asks the compositor for a lock (kept, so
     * the session can be locked again), and the lock while the session is locked
     */
    lock_view: Option<fn(&Monitor) -> LayerWindow>,
    lock_state: Option<SessionLockState>,
    session_lock: Option<SessionLock>,
    connection: Connection,

    // kept so they can be released when the mouse or keyboard is unplugged
    pointer_device: Option<ThemedPointer<()>>,
    keyboard_device: Option<WlKeyboard>,

    // files dragged in from other programs, none when the compositor lacks it
    data_device_manager: Option<DataDeviceManagerState>,
    data_device: Option<DataDevice>,

    // what the pointer was last set to on one of the windows, none after it leaves
    cursor_shown: Option<Cursor>,

    qh: QueueHandle<WaylandState>,
    loop_handle: LoopHandle<'static, WaylandState>,

    running: bool,
}

// the state is dropped before the event loop, which holds the connection the gpu draws through
pub struct WaylandApp {
    state: WaylandState,

    event_loop: EventLoop<'static, WaylandState>,
}

impl WaylandApp {
    pub fn new(
        views: Vec<fn() -> LayerWindow>,
        normal_views: Vec<NamedWindow>,
        per_monitor: Vec<fn(&Monitor) -> LayerWindow>,
        lock_view: Option<fn(&Monitor) -> LayerWindow>,
        handlers: Option<IpcHandlers>,
        scale_factor: ScaleFactor,
    ) -> Self {
        let connection = connect();

        let (globals, event_queue) =
            registry_queue_init(&connection).expect("failed to discover Wayland globals");

        let qh = event_queue.handle();

        let compositor =
            CompositorState::bind(&globals, &qh).expect("failed to bind wl_compositor");

        let layer_shell = LayerShell::bind(&globals, &qh).expect("failed to bind wlr-layer-shell");

        let xdg_shell = XdgShell::bind(&globals, &qh).expect("failed to bind xdg-shell");

        let shm = Shm::bind(&globals, &qh).expect("failed to bind wl_shm");

        let fractional_scale = globals.bind(&qh, 1..=1, ()).ok();
        let viewporter = globals.bind(&qh, 1..=1, ()).ok();

        let data_device_manager = DataDeviceManagerState::bind(&globals, &qh).ok();

        let event_loop = EventLoop::try_new().expect("failed to create event loop");
        let loop_handle = event_loop.handle();

        crate::timing::startup("wayland_globals");

        let has_ipc = handlers.is_some();

        // windows per monitor are opened once the compositor describes each monitor
        let mut state = WaylandState {
            windows: Vec::new(),

            lazy_plain_views: Vec::new(),
            recreate_attempts: std::collections::HashMap::new(),

            per_monitor,

            has_ipc,

            scale_factor,

            keyboard_focus: None,
            focused_output: None,

            registry: RegistryState::new(&globals),
            output: OutputState::new(&globals, &qh),
            seat: SeatState::new(&globals, &qh),

            compositor,
            layer_shell,
            xdg_shell,
            shm,

            fractional_scale,
            viewporter,

            lock_view,
            lock_state: None,
            session_lock: None,
            connection: connection.clone(),

            pointer_device: None,
            cursor_shown: None,
            keyboard_device: None,

            data_device_manager,
            data_device: None,

            qh,
            loop_handle: loop_handle.clone(),

            running: true,
        };

        for (id, view) in views.into_iter().enumerate() {
            state.lazy_plain_views.push(LazyPlainView {
                id,
                view,
                reads: std::collections::HashSet::new(),
            });
        }

        for (name, view) in normal_views {
            state.open_normal(name, view);
        }

        if lock_view.is_some() {
            state.lock_state = Some(SessionLockState::new(&globals, &state.qh));
        }

        crate::timing::startup("wayland_init_done");

        // a Lock::start before run() has no event loop to wake yet
        state.start_lock_if_asked();

        WaylandSource::new(connection, event_queue)
            .insert(loop_handle.clone())
            .expect("failed to insert Wayland source");

        if let Some(handlers) = handlers {
            socket::insert(&loop_handle, handlers);
        }

        wake::insert(&loop_handle);

        Self { state, event_loop }
    }

    pub fn run(&mut self) {
        while self.state.running {
            let _ = self.state.connection.flush();
            if let Some(err) = self.state.connection.protocol_error() {
                eprintln!("amane: fatal Wayland protocol error: {err:?}");
                break;
            }
            if let Err(err) = self.event_loop.dispatch(None, &mut self.state) {
                eprintln!("amane: event loop dispatch error: {err}");
                break;
            }
        }
    }
}

impl ProvidesRegistryState for WaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers![OutputState, SeatState];
}

// the cursor theme fallback draws its icons into shared memory
impl ShmHandler for WaylandState {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

fn connect() -> Connection {
    Connection::connect_to_env().expect("failed to connect to Wayland")
}

delegate_registry!(WaylandState);

delegate_dispatch2!(WaylandState);
