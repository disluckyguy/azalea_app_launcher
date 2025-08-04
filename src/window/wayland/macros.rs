//! It is necessary to store macros in a separate file due to a compilation error.
//! I believe this stems from the feature flags.
//! Related issue: <https://github.com/rust-lang/rust/issues/81066>

// --- Foreign Toplevel --- \\

#[macro_export]
macro_rules! delegate_foreign_toplevel_manager {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1: smithay_client_toolkit::globals::GlobalData
            ] => $crate::window::wayland::wlr_foreign_toplevel::manager::ToplevelManagerState
        );
    };
}

#[macro_export]
macro_rules! delegate_foreign_toplevel_handle {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty, udata: [$($udata: ty),*$(,)?]) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1: $udata,
            ] => $crate::window::wayland::wlr_foreign_toplevel::manager::ToplevelManagerState
        );
    };
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1: $crate::window::wayland::wlr_foreign_toplevel::handle::ToplevelHandleDataWrapper
            ] => $crate::window::wayland::wlr_foreign_toplevel::manager::ToplevelManagerState
        );
    };
}

#[macro_export]
macro_rules! delegate_workspace_manager {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                wayland_protocols::ext::workspace::v1::client::ext_workspace_manager_v1::ExtWorkspaceManagerV1: smithay_client_toolkit::globals::GlobalData
            ] => $crate::window::wayland::ext_workspace::manager::WorkspaceManagerState
        );
    };
}

#[macro_export]
macro_rules! delegate_workspace_handle {
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty, udata: [$($udata: ty),*$(,)?]) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                 ExtWorkspaceHandleV1 $udata,
            ] => $crate::window::wayland::ext_workspace::manager::WorkspaceManagerState
        );
    };
    ($(@<$( $lt:tt $( : $clt:tt $(+ $dlt:tt )* )? ),+>)? $ty: ty) => {
        wayland_client::delegate_dispatch!($(@< $( $lt $( : $clt $(+ $dlt )* )? ),+ >)? $ty:
            [
                wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::ExtWorkspaceHandleV1: $crate::window::wayland::ext_workspace::handle::WorkspaceHandleDataWrapper
            ] => $crate::window::wayland::ext_workspace::manager::WorkspaceManagerState
        );
    };
}
