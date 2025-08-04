use libazalea::reexports::iced::{
    futures::{SinkExt, Stream},
    stream,
};
use smithay_client_toolkit::reexports::calloop;
use tokio::sync::broadcast::{Receiver, channel};
use wayland::Environment;

use wayland::{Event, Request};

use crate::{error::ERR_CHANNEL_SEND, runtime};

pub mod wayland;

#[derive(Debug)]
pub struct WaylandClient {
    pub request_sender: calloop::channel::Sender<Request>,
    pub event_receiver: Receiver<Event>,
}

impl WaylandClient {
    pub fn new() -> Self {
        let (event_sender, event_receiver) = channel(32);
        let (request_sender, request_receiver) = calloop::channel::channel();

        runtime().spawn(async move {
            Environment::spawn(event_sender, request_receiver);
        });

        WaylandClient {
            event_receiver,
            request_sender,
        }
    }
}

#[derive(Debug, Clone)]
pub enum WaylandMessage {
    Ready(calloop::channel::Sender<Request>),
    Event(Event),
}

pub fn subscribe() -> impl Stream<Item = WaylandMessage> {
    stream::channel(100, async move |mut sender| {
        let client = WaylandClient::new();
        let mut receiver = client.event_receiver;
        sender
            .send(WaylandMessage::Ready(client.request_sender.clone()))
            .await
            .expect(ERR_CHANNEL_SEND);

        while let Ok(event) = receiver.recv().await {
            println!("sending event");
            sender
                .send(WaylandMessage::Event(event))
                .await
                .expect(ERR_CHANNEL_SEND);
        }
    })
}
