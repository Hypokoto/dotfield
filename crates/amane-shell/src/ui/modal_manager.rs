//! Modal Manager for Amane desktop shell.
//! Provides centralized, explicit `ShellModalState` mutual-exclusion state management,
//! eliminating N*(N-1) cross-modal close cascades and implicit `open: bool` flags.

use std::cell::RefCell;

use amane::Service;

use crate::ui::animation::{
    MOTION_EFFECTS_CURVE, PANEL_CLOSE_DAMPING, PANEL_OPEN_DAMPING, PANEL_STIFFNESS, PanelMotion,
    PanelSpring, cubic_bezier,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ModalType {
    ControlCenter = 0,
    Calendar = 1,
    DisplayConfig = 2,
    Powermenu = 3,
    ScreenRecord = 4,
    StartMenu = 5,
    Overview = 6,
    Settings = 7,
}

impl ModalType {
    const COUNT: usize = 8;
}

/// Explicit, mutually-exclusive modal state machine.
/// Only one modal can be open at any time; `Closed` means no modal is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShellModalState {
    #[default]
    Closed,
    Open(ModalType),
}

impl ShellModalState {
    pub fn open(&mut self, modal: ModalType) {
        *self = Self::Open(modal);
    }

    pub fn close(&mut self, modal: ModalType) {
        if *self == Self::Open(modal) {
            *self = Self::Closed;
        }
    }

    pub fn toggle(&mut self, modal: ModalType) -> bool {
        if *self == Self::Open(modal) {
            *self = Self::Closed;
            false
        } else {
            *self = Self::Open(modal);
            true
        }
    }

    pub fn close_all(&mut self) {
        *self = Self::Closed;
    }

    pub fn is_open(self, modal: ModalType) -> bool {
        self == Self::Open(modal)
    }

    pub fn active(self) -> Option<ModalType> {
        match self {
            Self::Closed => None,
            Self::Open(modal) => Some(modal),
        }
    }
}

#[derive(Default)]
pub struct ShellModalService {
    pub state: ShellModalState,
}

impl Service for ShellModalService {
    fn new() -> Self {
        Self::default()
    }

    fn listen() {}
}

/// Evaluates the spring animation for `modal` against `ShellModalService`.
pub fn modal_motion(modal: ModalType) -> PanelMotion {
    let is_open = ShellModalService::read().state.is_open(modal);

    thread_local! {
        static SPRINGS: RefCell<[PanelSpring; ModalType::COUNT]> = RefCell::new([
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
            PanelSpring::new(0.0, PANEL_STIFFNESS, PANEL_CLOSE_DAMPING),
        ]);
    }

    SPRINGS.with(|cell| {
        let mut springs = cell.borrow_mut();
        let spring = &mut springs[modal as usize];

        let (target, damping) = if is_open {
            (1.0, PANEL_OPEN_DAMPING)
        } else {
            (0.0, PANEL_CLOSE_DAMPING)
        };
        spring.set_target(target, damping);

        let animating = spring.is_moving();
        let progress = if animating {
            let v = spring.advance();
            if spring.is_moving() {
                amane::request_frame();
            }
            v
        } else {
            spring.value()
        };

        let alpha = cubic_bezier(MOTION_EFFECTS_CURVE, (progress * 1.15).clamp(0.0, 1.0));
        let still_animating = spring.is_moving();

        PanelMotion {
            progress,
            alpha,
            visible: is_open || progress > 0.002 || still_animating,
            animating: still_animating,
        }
    })
}

pub struct ModalManager;

impl ModalManager {
    /// Opens the specified modal exclusively, closing any other active modal.
    pub fn open_exclusive(target: ModalType) {
        ShellModalService::write().state.open(target);
    }

    /// Closes a specific modal if it is currently open.
    pub fn close(target: ModalType) {
        ShellModalService::write().state.close(target);
    }

    /// Toggles a specific modal exclusively, returning whether it is now open.
    pub fn toggle(target: ModalType) -> bool {
        ShellModalService::write().state.toggle(target)
    }

    /// Returns true if the given modal is currently open.
    pub fn is_open(target: ModalType) -> bool {
        ShellModalService::read().state.is_open(target)
    }

    /// Closes all open modals.
    pub fn close_all() {
        ShellModalService::write().state.close_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_modal_state_transitions_are_mutually_exclusive() {
        let mut state = ShellModalState::Closed;
        assert_eq!(state.active(), None);

        state.open(ModalType::StartMenu);
        assert!(state.is_open(ModalType::StartMenu));
        assert!(!state.is_open(ModalType::Settings));

        state.open(ModalType::Settings);
        assert!(state.is_open(ModalType::Settings));
        assert!(!state.is_open(ModalType::StartMenu));

        assert!(!state.toggle(ModalType::Settings));
        assert_eq!(state.active(), None);

        assert!(state.toggle(ModalType::Calendar));
        assert!(state.is_open(ModalType::Calendar));

        state.close(ModalType::StartMenu);
        assert!(state.is_open(ModalType::Calendar));

        state.close_all();
        assert_eq!(state.active(), None);
    }

    #[test]
    fn test_modal_manager_close_all() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        ModalManager::close_all();
        assert_eq!(ShellModalService::read().state, ShellModalState::Closed);
    }

    #[test]
    fn test_modal_manager_open_exclusive() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        ModalManager::open_exclusive(ModalType::StartMenu);
        assert!(ModalManager::is_open(ModalType::StartMenu));
        ModalManager::open_exclusive(ModalType::ControlCenter);
        assert!(!ModalManager::is_open(ModalType::StartMenu));
        assert!(ModalManager::is_open(ModalType::ControlCenter));
        ModalManager::close_all();
        assert_eq!(ShellModalService::read().state, ShellModalState::Closed);
    }
}
