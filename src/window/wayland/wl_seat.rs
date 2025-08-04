#![expect(unused_variables)]
use super::Environment;
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, QueueHandle};

impl Environment {
    /// Gets the default seat.
    pub(crate) fn default_seat(&self) -> WlSeat {
        self.seat_state.seats().next().expect("one seat to exist")
    }
}

impl SeatHandler for Environment {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _seat: WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        _: Capability,
    ) {

        //println!("new capability");

        // if !self.data_control_devices.iter_mut().any(|device| device.seat == seat) {
        // println!("adding device");
        //  let manager = &self.data_control_device_manager;
        //  let data_control_device = manager.get_data_device(qh, &seat);
        //  self.data_control_devices.push(DataControlDeviceEntry {
        //     device: data_control_device,
        //     seat,
        //  });
        // }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: WlSeat,
        _: Capability,
    ) {

        //self.data_control_devices.retain(|entry| entry.seat != seat);
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _seat: WlSeat) {}
}
