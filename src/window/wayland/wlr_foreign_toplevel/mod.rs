pub mod handle;
pub mod manager;

use std::sync::atomic::{AtomicUsize, Ordering};

use handle::{ToplevelHandle, ToplevelHandleData, ToplevelInfo};

use crate::error::{ERR_CHANNEL_SEND, ERR_MUTEX_LOCK};
use crate::window::wayland::Event;

use self::handle::ToplevelHandleHandler;
use self::manager::ToplevelManagerHandler;
use super::Environment;

#[derive(Debug, Clone)]
pub enum ToplevelEvent {
    NewToplevel(ToplevelHandleData),
    ToplevelDone(ToplevelHandleData),
    ToplevelUpdate(ToplevelHandleData),
    ToplevelClose(ToplevelHandleData),
}

#[expect(dead_code)]
#[derive(Debug, Clone)]
pub enum ToplevelRequest {
    WindowFocus(usize),
    WindowClose(usize),
    WindowMinimize(usize),
    WindowUnminimize(usize),
}

static COUNTER: AtomicUsize = AtomicUsize::new(1);
pub fn unique_id() -> usize {
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

impl ToplevelManagerHandler for Environment {
    fn new_toplevel(
        &mut self,
        _connection: &wayland_client::Connection,
        _queue_handle: &wayland_client::QueueHandle<Self>,
        toplevel: ToplevelHandle,
    ) {
        let data = toplevel.data();
        let inner = data.inner.lock().expect(ERR_MUTEX_LOCK).clone();
        let toplevel_data = inner.clone();
        drop(inner);
        self.toplevels.push(toplevel);

        let sender = self.event_sender.clone();

        sender
            .send(Event::Toplevel(ToplevelEvent::NewToplevel(toplevel_data)))
            .expect(ERR_CHANNEL_SEND);
    }
}

impl ToplevelHandleHandler for Environment {
    fn closed(
        &mut self,
        _connection: &wayland_client::Connection,
        _queue_handle: &wayland_client::QueueHandle<Self>,
        toplevel: ToplevelHandle,
    ) {
        self.toplevels.retain(|h| *h != toplevel);
        let data = toplevel.data();
        let inner = data.inner.lock().expect(ERR_MUTEX_LOCK).clone();
        self.event_sender
            .send(Event::Toplevel(ToplevelEvent::ToplevelClose(inner)))
            .expect(ERR_CHANNEL_SEND);
    }

    fn done(
        &mut self,
        _connection: &wayland_client::Connection,
        _queue_handle: &wayland_client::QueueHandle<Self>,
        toplevel: ToplevelHandle,
        _info: ToplevelInfo,
    ) {
        let data = toplevel.data();
        let inner = data.inner.lock().expect(ERR_MUTEX_LOCK).clone();
        println!("sending done");
        self.event_sender
            .send(Event::Toplevel(ToplevelEvent::ToplevelDone(inner)))
            .expect(ERR_CHANNEL_SEND);
    }

    fn update(
        &mut self,
        _connection: &wayland_client::Connection,
        _queue_handle: &wayland_client::QueueHandle<Self>,
        toplevel: ToplevelHandle,
    ) {
        let data = toplevel.data();
        let inner = data.inner.lock().expect(ERR_MUTEX_LOCK).clone();

        self.event_sender
            .send(Event::Toplevel(ToplevelEvent::ToplevelUpdate(inner)))
            .expect(ERR_CHANNEL_SEND);
    }
}
