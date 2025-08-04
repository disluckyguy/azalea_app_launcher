use std::sync::{Arc, Mutex};

use crate::error::{ERR_MUTEX_LOCK, ERR_WAYLAND_DATA};

use super::manager::ToplevelManagerState;
use super::unique_id;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    Event, ZwlrForeignToplevelHandleV1,
};

#[derive(Debug, Clone)]
pub struct ToplevelHandle {
    pub handle: ZwlrForeignToplevelHandleV1,
}

impl PartialEq for ToplevelHandle {
    fn eq(&self, other: &Self) -> bool {
        self.handle == other.handle
    }
}

impl ToplevelHandle {
    pub fn data(&self) -> &ToplevelHandleDataWrapper {
        self.handle
            .data::<ToplevelHandleDataWrapper>()
            .expect(ERR_WAYLAND_DATA)
    }
}

#[derive(Debug, Default)]
pub struct ToplevelHandleDataWrapper {
    pub inner: Arc<Mutex<ToplevelHandleData>>,
}

#[derive(Debug, Clone, Default)]
pub struct ToplevelHandleData {
    initial_done: bool,
    closed: bool,
    output: Option<WlOutput>,
    current_info: Option<ToplevelInfo>,
    pending_info: ToplevelInfo,
}

impl ToplevelHandleData {
    pub fn info(&self) -> Option<ToplevelInfo> {
        self.current_info.clone()
    }

    pub fn id(&self) -> usize {
        self.pending_info.id
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToplevelInfo {
    pub id: usize,
    pub app_id: String,
    pub title: String,
    pub fullscreen: bool,
    pub focused: bool,
    pub minimized: bool,
    pub maximized: bool,
}

impl Default for ToplevelInfo {
    fn default() -> Self {
        Self {
            id: unique_id(),
            app_id: String::new(),
            title: String::new(),
            fullscreen: false,
            focused: false,
            maximized: false,
            minimized: false,
        }
    }
}

pub trait ToplevelHandleDataExt {
    fn toplevel_handle_data(&self) -> &ToplevelHandleDataWrapper;
}

impl ToplevelHandleDataExt for ToplevelHandleDataWrapper {
    fn toplevel_handle_data(&self) -> &ToplevelHandleDataWrapper {
        self
    }
}

pub trait ToplevelHandleHandler: Sized {
    fn closed(
        &mut self,
        connection: &Connection,
        queue_handle: &QueueHandle<Self>,
        toplevel: ToplevelHandle,
    );
    fn done(
        &mut self,
        connection: &Connection,
        queue_handle: &QueueHandle<Self>,
        toplevel: ToplevelHandle,
        info: ToplevelInfo,
    );
    fn update(
        &mut self,
        connection: &Connection,
        queue_handle: &QueueHandle<Self>,
        toplevel: ToplevelHandle,
    );
}

impl<D, U> Dispatch<ZwlrForeignToplevelHandleV1, U, D> for ToplevelManagerState
where
    D: Dispatch<ZwlrForeignToplevelHandleV1, U> + ToplevelHandleHandler,
    U: ToplevelHandleDataExt,
{
    fn event(
        state: &mut D,
        handle: &ZwlrForeignToplevelHandleV1,
        event: Event,
        data: &U,
        conn: &Connection,
        qh: &QueueHandle<D>,
    ) {
        let data = data.toplevel_handle_data();

        match event {
            Event::Title { title } => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.pending_info.title = title;
            }
            Event::AppId { app_id } => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.pending_info.app_id = app_id;
            }
            Event::OutputEnter { output } => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.output = Some(output);
            }
            Event::OutputLeave { output: _ } => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.output = None;
            }
            Event::State {
                state: toplevel_state,
            } => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                let maximized = toplevel_state.get(0).map(|v| v == &0).unwrap_or(false);
                inner.pending_info.maximized = maximized;
                if toplevel_state.contains(&1) {
                    inner.pending_info.minimized = true;
                } else {
                    inner.pending_info.minimized = false;
                }
                if toplevel_state.contains(&2) {
                    inner.pending_info.focused = true;
                } else {
                    inner.pending_info.focused = false;
                }
                if toplevel_state.contains(&3) {
                    inner.pending_info.fullscreen = true;
                } else {
                    inner.pending_info.fullscreen = false;
                }
            }
            Event::Done => {
                //println!("Changes Done");

                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.current_info = Some(inner.pending_info.clone());
                let current_info = inner.current_info.clone().unwrap();

                if inner.initial_done {
                    drop(inner);

                    state.update(
                        &conn,
                        &qh,
                        ToplevelHandle {
                            handle: handle.clone(),
                        },
                    );
                } else {
                    inner.initial_done = true;

                    drop(inner);

                    state.done(
                        &conn,
                        &qh,
                        ToplevelHandle {
                            handle: handle.clone(),
                        },
                        current_info,
                    );
                }
            }
            Event::Closed => {
                let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);
                inner.closed = true;

                drop(inner);

                state.closed(
                    &conn,
                    &qh,
                    ToplevelHandle {
                        handle: handle.clone(),
                    },
                );
            }
            Event::Parent { parent: _ } => {}
            _ => todo!(),
        }
    }
}
