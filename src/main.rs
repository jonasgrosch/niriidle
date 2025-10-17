#[cfg(target_os = "linux")] mod config;
#[cfg(target_os = "linux")] mod inhibit;
mod logging;
#[cfg(target_os = "linux")] mod spawn;
#[cfg(target_os = "linux")] mod dbus;
#[cfg(target_os = "linux")] mod wayland;

use clap::{Arg, ArgAction, Command};
use tracing::{error, info};
use calloop::EventLoop;
#[cfg(target_os = "linux")]
use wayland_client::Connection;
#[cfg(target_os = "linux")]
use calloop_wayland_source::WaylandSource;
#[cfg(target_os = "linux")]
use crate::dbus::login1::Login1;
#[cfg(target_os = "linux")]
use crate::dbus::login1::Event as LoginEvent;
#[cfg(target_os = "linux")]
use crate::config::InhibitMode;
#[cfg(target_os = "linux")]
use calloop::generic::Generic;
#[cfg(target_os = "linux")]
use calloop::{Interest, Mode};
#[cfg(unix)]
use std::os::fd::AsRawFd;
#[cfg(target_os = "linux")]
use wayland_client::globals::registry_queue_init;
#[cfg(target_os = "linux")]
use wayland_client::protocol::wl_seat::WlSeat;
#[cfg(target_os = "linux")]
use crate::wayland::ext_idle::ext_idle_notifier_v1::ExtIdleNotifierV1;
#[cfg(target_os = "linux")]
use crate::wayland::ext_idle::IdleEventSink;
#[cfg(target_os = "linux")]
use crate::wayland::ext_idle::ext_idle_notification_v1::ExtIdleNotificationV1;
#[cfg(target_os = "linux")]
use wayland_client::{Dispatch, QueueHandle};

#[cfg(target_os = "linux")]
#[derive(Debug)]
struct AppState {
    cfg: config::RootConfig,
    #[cfg(target_os = "linux")]
    wl_conn: Option<Connection>,
    #[cfg(target_os = "linux")]
    login1: Option<Login1>,
    #[cfg(target_os = "linux")]
    wl_seat: Option<WlSeat>,
    #[cfg(target_os = "linux")]
    wl_idle_notifier: Option<ExtIdleNotifierV1>,
    #[cfg(target_os = "linux")]
    wl_idle_notifications: Vec<ExtIdleNotificationV1>,
    #[cfg(target_os = "linux")]
    login_rx: Option<crossbeam_channel::Receiver<LoginEvent>>,
    #[cfg(target_os = "linux")]
    sleep_inhibit_fd: Option<zbus::zvariant::OwnedFd>,
    is_locked: bool,
}

fn cli() -> Command {
    Command::new("niriidle")
        .about("Idle management daemon for Wayland (Niri-first)")
        .arg(
            Arg::new("config")
                .short('c')
                .long("config")
                .value_name("PATH")
                .help("Path to KDL config file")
                .num_args(1),
        )
        .arg(Arg::new("quiet").short('q').long("quiet").action(ArgAction::SetTrue))
        .arg(Arg::new("verbose").short('v').long("verbose").action(ArgAction::SetTrue))
        .arg(Arg::new("version").short('V').long("version").action(ArgAction::SetTrue))
}

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    let matches = cli().get_matches();

    // logging first
    logging::init(matches.get_flag("quiet"), matches.get_flag("verbose"));

    if matches.get_flag("version") {
        println!("niriidle v{}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let config_path = matches.get_one::<String>("config").cloned();
    let cfg = config::load_config(config_path.as_deref())?;
    if cfg.listeners.is_empty() {
        error!("no listeners configured");
        std::process::exit(1);
    }

    info!("loaded {} listener(s)", cfg.listeners.len());

    // Event loop skeleton (Wayland + zbus sources will be added next)
    let mut event_loop: EventLoop<AppState> = EventLoop::try_new()?;
    let handle = event_loop.handle();
    let mut state = AppState { cfg, #[cfg(target_os = "linux")] wl_conn: None, #[cfg(target_os = "linux")] login1: None, #[cfg(target_os = "linux")] wl_seat: None, #[cfg(target_os = "linux")] wl_idle_notifier: None, #[cfg(target_os = "linux")] wl_idle_notifications: Vec::new(), #[cfg(target_os = "linux")] login_rx: None, #[cfg(target_os = "linux")] sleep_inhibit_fd: None, is_locked: false };

    // Periodic timer to keep the loop active and as a placeholder hook
    let timer = calloop::timer::Timer::from_duration(std::time::Duration::from_secs(5));
    handle.insert_source(timer, |_, _, data: &mut AppState| {
        tracing::trace!(listeners = data.cfg.listeners.len(), "tick");
        calloop::timer::TimeoutAction::ToDuration(std::time::Duration::from_secs(5))
    }).expect("insert timer");

    // Wayland integration
    #[cfg(target_os = "linux")]
    if let Ok(conn) = Connection::connect_to_env() {
        // Initialize registry and event queue
        let (globals, mut event_queue) = match registry_queue_init(&conn) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(error = %e, "failed to init wayland registry");
                return Ok(());
            }
        };
        let qh = event_queue.handle();

        // Try binding wl_seat and ext_idle_notifier_v1
        let seat: Option<WlSeat> = globals.bind(&qh, 1..=9, ()).ok();
        let notifier: Option<ExtIdleNotifierV1> = globals.bind(&qh, 1..=1, ()).ok();

        state.wl_seat = seat.clone();
        state.wl_idle_notifier = notifier.clone();

        // Create ext-idle notifications per listener
        if let (Some(seat), Some(notifier)) = (seat, notifier) {
            for (idx, l) in state.cfg.listeners.iter().enumerate() {
                let timeout_ms: u32 = l.timeout.saturating_mul(1000).min(u64::from(u32::MAX) as u64) as u32;
                let n = if state.cfg.general.ignore_wayland_inhibit || l.ignore_inhibit {
                    notifier.get_input_idle_notification(&qh, timeout_ms, &seat, idx)
                } else {
                    notifier.get_idle_notification(&qh, timeout_ms, &seat, idx)
                };
                state.wl_idle_notifications.push(n);
            }
        } else {
            tracing::warn!("missing wl_seat or ext_idle_notifier_v1; idle listeners disabled");
        }

        let source = WaylandSource::new(conn.clone(), event_queue);
        state.wl_conn = Some(conn);
        handle.insert_source(source, |_event, _qh, _data: &mut AppState| {
            // Wayland events are dispatched; specific protocol handlers will be added later.
            Ok(0)
        }).expect("insert wayland source");
    } else {
        tracing::warn!("could not connect to Wayland compositor");
    }

    // DBus (login1) connection (blocking API for now)
    #[cfg(target_os = "linux")]
    match Login1::connect_system() {
        Ok(mut l1) => {
            if let Err(e) = l1.get_session_auto() {
                tracing::warn!(error = %e, "login1 GetSession failed");
            }

            // Add match rules for the signals we care about
            if let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&l1.conn) {
                let _ = dbus.add_match_rule("type='signal',path='/org/freedesktop/login1',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'");
                if let Some(path) = l1.session_path.as_ref() {
                    let rule_lock = format!("type='signal',path='{}',interface='org.freedesktop.login1.Session',member='Lock'", path);
                    let rule_unlock = format!("type='signal',path='{}',interface='org.freedesktop.login1.Session',member='Unlock'", path);
                    let _ = dbus.add_match_rule(&rule_lock);
                    let _ = dbus.add_match_rule(&rule_unlock);
                }
            }

            // Register the DBus FD with calloop and process messages on readiness
            #[cfg(target_os = "linux")]
            {
                // TODO: integrate blocking zbus with calloop if needed on Linux builds.
            }

            state.login1 = Some(l1);
        }
        Err(e) => tracing::warn!(error = %e, "could not connect to login1"),
    }

    // ScreenSaver provider skipped for non-Linux builds.

    event_loop.run(None, &mut state, |_data| {})?;

    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() -> anyhow::Result<()> {
    logging::init(false, false);
    println!("niriidle: Linux-only. Build and run on a Linux system.");
    Ok(())
}

#[cfg(target_os = "linux")]
impl IdleEventSink for AppState {
    fn on_idled(&mut self, idx: usize) {
        if let Some(cmd) = self.cfg.listeners.get(idx).and_then(|l| l.on_timeout.as_deref()) {
            crate::spawn::spawn_shell(cmd);
        }
    }
    fn on_resumed(&mut self, idx: usize) {
        if let Some(cmd) = self.cfg.listeners.get(idx).and_then(|l| l.on_resume.as_deref()) {
            crate::spawn::spawn_shell(cmd);
        }
    }
}

#[cfg(target_os = "linux")]
fn handle_login_event(data: &mut AppState, ev: LoginEvent) {
    match ev {
        LoginEvent::PrepareForSleep(to_sleep) => {
            if to_sleep {
                if let Some(cmd) = data.cfg.general.before_sleep_cmd.as_deref() { crate::spawn::spawn_shell(cmd); }
            } else {
                if let Some(cmd) = data.cfg.general.after_sleep_cmd.as_deref() { crate::spawn::spawn_shell(cmd); }
            }
        }
        LoginEvent::Lock => {
            data.is_locked = true;
            if let Some(cmd) = data.cfg.general.on_lock_cmd.as_deref() { crate::spawn::spawn_shell(cmd); }
            if matches!(data.cfg.general.inhibit_sleep, InhibitMode::WaitUntilLocked) {
                if data.sleep_inhibit_fd.is_none() {
                    if let Some(l1) = &data.login1 { if let Ok(fd) = l1.inhibit_sleep() { data.sleep_inhibit_fd = Some(fd); } }
                }
            }
        }
        LoginEvent::Unlock => {
            data.is_locked = false;
            if let Some(cmd) = data.cfg.general.on_unlock_cmd.as_deref() { crate::spawn::spawn_shell(cmd); }
        }
    }
}


