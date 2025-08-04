use super::handle::{
    ToplevelHandle, ToplevelHandleDataExt, ToplevelHandleDataWrapper, ToplevelHandleHandler,
};
use smithay_client_toolkit::error::GlobalError;
use smithay_client_toolkit::globals::{GlobalData, ProvidesBoundGlobal};
use std::marker::PhantomData;
use wayland_client::globals::{BindError, GlobalList};
use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1,
    zwlr_foreign_toplevel_manager_v1::{Event, ZwlrForeignToplevelManagerV1},
};

#[derive(Debug)]
pub struct ToplevelManagerState<V = ToplevelHandleDataWrapper> {
    manager: ZwlrForeignToplevelManagerV1,
    _phantom: PhantomData<V>,
}

impl ToplevelManagerState {
    pub fn bind<State>(globals: &GlobalList, qh: &QueueHandle<State>) -> Result<Self, BindError>
    where
        State: Dispatch<ZwlrForeignToplevelManagerV1, GlobalData, State> + 'static,
    {
        let manager = globals.bind(qh, 1..=3, GlobalData)?;
        Ok(Self {
            manager,
            _phantom: PhantomData,
        })
    }
}

pub trait ToplevelManagerHandler: Sized {
    fn new_toplevel(
        &mut self,
        connection: &Connection,
        queue_handle: &QueueHandle<Self>,
        toplevel: ToplevelHandle,
    );
}

impl ProvidesBoundGlobal<ZwlrForeignToplevelManagerV1, 3> for ToplevelManagerState {
    fn bound_global(&self) -> Result<ZwlrForeignToplevelManagerV1, GlobalError> {
        Ok(self.manager.clone())
    }
}

impl<D, V> Dispatch<ZwlrForeignToplevelManagerV1, GlobalData, D> for ToplevelManagerState<V>
where
    D: Dispatch<ZwlrForeignToplevelManagerV1, GlobalData>
        + Dispatch<ZwlrForeignToplevelHandleV1, V>
        + ToplevelManagerHandler
        + ToplevelHandleHandler
        + 'static,
    V: ToplevelHandleDataExt + Default + 'static + Send + Sync,
{
    event_created_child!(D, ZwlrForeignToplevelManagerV1, [
        0 => (ZwlrForeignToplevelHandleV1, V::default())
    ]);

    fn event(
        state: &mut D,
        _toplevel_manager: &ZwlrForeignToplevelManagerV1,
        event: Event,
        _data: &GlobalData,
        conn: &Connection,
        qhandle: &QueueHandle<D>,
    ) {
        println!("Toplevel Manager Event");
        match event {
            Event::Toplevel { toplevel } => {
                // let data = toplevel.data::<ToplevelHandleDataWrapper>().expect(ERR_WAYLAND_DATA);
                // let mut inner = data.inner.lock().expect(ERR_MUTEX_LOCK);

                state.new_toplevel(conn, qhandle, ToplevelHandle { handle: toplevel });
            }
            _ => {}
        }
    }
}
