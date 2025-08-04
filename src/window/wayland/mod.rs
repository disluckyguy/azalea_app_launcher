mod macros;
mod wl_output;
mod wl_seat;
pub mod wlr_foreign_toplevel;

use std::process::exit;
use tokio::sync::broadcast::Sender;
use wlr_foreign_toplevel::handle::ToplevelHandle;

use crate::error::ERR_MUTEX_LOCK;
use crate::window::wayland::wlr_foreign_toplevel::ToplevelRequest;
use crate::{delegate_foreign_toplevel_handle, delegate_foreign_toplevel_manager};
use smithay_client_toolkit::output::OutputState;
use smithay_client_toolkit::reexports::calloop::{self, EventLoop};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::SeatState;
use smithay_client_toolkit::{
    delegate_output, delegate_registry, delegate_seat, registry_handlers,
};
use wayland_client::Connection;
use wayland_client::globals::registry_queue_init;
pub use wl_output::OutputEvent;
use wlr_foreign_toplevel::ToplevelEvent;
use wlr_foreign_toplevel::manager::ToplevelManagerState;

#[expect(dead_code)]
#[derive(Debug, Clone)]
pub enum Event {
    Output(OutputEvent),
    Toplevel(ToplevelEvent),
}

#[derive(Debug, Clone)]
pub enum Request {
    Toplevel(ToplevelRequest),
}

#[derive(Debug)]
pub struct Environment {
    // Event and request channels
    event_sender: Sender<Event>,
    // Common Wayland
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    toplevels: Vec<ToplevelHandle>,
}

delegate_registry!(Environment);

delegate_output!(Environment);
delegate_seat!(Environment);

delegate_foreign_toplevel_manager!(Environment);
delegate_foreign_toplevel_handle!(Environment);

impl Environment {
    /// Spawn the wayland environment
    /// This function binds to each wayland protocols we need, and starts the event loop
    /// It takes the sender for the events in the environment, and the receiver to request from users
    /// This function should only be called once
    pub fn spawn(
        event_sender: Sender<Event>,
        request_receiver: calloop::channel::Channel<Request>,
    ) {
        let conn = Connection::connect_to_env().expect("Failed to connect to Wayland compositor");
        let (globals, queue) =
            registry_queue_init(&conn).expect("Failed to retrieve Wayland globals");

        let qh = queue.handle();
        let mut event_loop = EventLoop::<Self>::try_new().expect("Failed to create new event loop");

        WaylandSource::new(conn, queue)
            .insert(event_loop.handle())
            .expect("Failed to insert Wayland event queue into event loop");

        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(request_receiver, Self::on_request)
            .expect("Couldn't insert source");

        // Initialize the registry handling
        // so other parts of Smithay's client toolkit may bind globals.
        let registry_state = RegistryState::new(&globals);

        let output_state = OutputState::new(&globals, &qh);
        let seat_state = SeatState::new(&globals, &qh);

        ToplevelManagerState::bind(&globals, &qh)
            .expect("to bind to wlr_foreign_toplevel_manager global");

        let mut env = Self {
            event_sender,
            registry_state,
            output_state,
            seat_state,
            toplevels: vec![],
        };

        loop {
            if let Err(_) = event_loop.dispatch(None, &mut env) {
                exit(1)
            }
        }
    }

    fn on_request(event: calloop::channel::Event<Request>, _metadata: &mut (), env: &mut Self) {
        match event {
            calloop::channel::Event::Msg(request) => match request {
                Request::Toplevel(request) => match request {
                    ToplevelRequest::WindowFocus(id) => {
                        let handle = env
                            .toplevels
                            .iter()
                            .find(|i| i.data().inner.lock().expect(ERR_MUTEX_LOCK).id() == id);
                        if let Some(handle) = handle {
                            handle.handle.activate(&env.default_seat());
                        }
                    }
                    ToplevelRequest::WindowClose(_) => todo!(),
                    ToplevelRequest::WindowMinimize(id) => {
                        let handle = env
                            .toplevels
                            .iter()
                            .find(|i| i.data().inner.lock().expect(ERR_MUTEX_LOCK).id() == id);
                        if let Some(handle) = handle {
                            handle.handle.set_minimized();
                        }
                    }
                    ToplevelRequest::WindowUnminimize(id) => {
                        let handle = env
                            .toplevels
                            .iter()
                            .find(|i| i.data().inner.lock().expect(ERR_MUTEX_LOCK).id() == id);

                        if let Some(handle) = handle {
                            handle.handle.unset_minimized();
                        }
                    }
                },
            },
            calloop::channel::Event::Closed => {}
        }
    }
}

impl ProvidesRegistryState for Environment {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}
