#![cfg(target_os = "linux")]
#[cfg(target_os = "linux")]
mod proto {
    wayland_client::protocol::include_protocol!("../../protocols/ext-idle-notify-v1.xml");
}
#[cfg(target_os = "linux")]
pub use proto::ext_idle_notification_v1;
#[cfg(target_os = "linux")]
pub use proto::ext_idle_notifier_v1;

#[cfg(target_os = "linux")]
use wayland_client::{Connection, Dispatch, QueueHandle};
#[cfg(target_os = "linux")]
use wayland_client::protocol::wl_seat::WlSeat;

// Handlers for ext_idle_notification_v1
#[derive(Debug, Default)]
pub struct IdleNotifData;

pub trait IdleEventSink {
    fn on_idled(&mut self, idx: usize);
    fn on_resumed(&mut self, idx: usize);
}

#[cfg(target_os = "linux")]
impl<D> Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, usize, D> for D
where
    D: IdleEventSink + Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, (), D> + 'static,
{
    fn event(
        state: &mut D,
        _proxy: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        data: &usize,
        _conn: &Connection,
        _qh: &QueueHandle<D>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => {
                state.on_idled(*data);
            }
            ext_idle_notification_v1::Event::Resumed => {
                state.on_resumed(*data);
            }
            _ => {}
        }
    }
}

#[cfg(target_os = "linux")]
impl<D> Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, (), D> for D
where
    D: 'static,
{
    fn event(
        _state: &mut D,
        _proxy: &ext_idle_notifier_v1::ExtIdleNotifierV1,
        _event: ext_idle_notifier_v1::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<D>,
    ) {
    }
}



