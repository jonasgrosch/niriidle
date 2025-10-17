//! Blocking zbus helpers for login1.
use zbus::{blocking::Connection, zvariant::{OwnedObjectPath, OwnedFd}};
use crossbeam_channel::Sender;
use std::thread;

#[derive(Debug)]
pub struct Login1 {
    pub conn: Connection,
    pub manager: zbus::blocking::Proxy<'static>,
    pub session_path: Option<OwnedObjectPath>,
}

impl Login1 {
    pub fn connect_system() -> anyhow::Result<Self> {
        let conn = Connection::system()?;
        let manager = zbus::blocking::ProxyBuilder::new_bare(&conn)
            .destination("org.freedesktop.login1")?
            .path("/org/freedesktop/login1")?
            .interface("org.freedesktop.login1.Manager")?
            .build()?;

        Ok(Self { conn, manager, session_path: None })
    }

    pub fn get_session_auto(&mut self) -> anyhow::Result<()> {
        let (path,): (OwnedObjectPath,) = self
            .manager
            .call("GetSession", &(String::from("auto")))?;
        self.session_path = Some(path);
        Ok(())
    }

    pub fn spawn_signal_thread(&self, session_path: Option<OwnedObjectPath>, tx: Sender<Event>) -> thread::JoinHandle<()> {
        let conn = self.conn.clone();
        thread::spawn(move || {
            // Subscribe to signals
            if let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&conn) {
                let _ = dbus.add_match_rule("type='signal',path='/org/freedesktop/login1',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'");
                if let Some(path) = session_path.as_ref() {
                    let rule_lock = format!("type='signal',path='{}',interface='org.freedesktop.login1.Session',member='Lock'", path);
                    let rule_unlock = format!("type='signal',path='{}',interface='org.freedesktop.login1.Session',member='Unlock'", path);
                    let _ = dbus.add_match_rule(&rule_lock);
                    let _ = dbus.add_match_rule(&rule_unlock);
                }
            }

            // Receive loop
            loop {
                match conn.receive_message() {
                    Ok(msg) => {
                        let path = msg.path().map(|p| p.to_string()).unwrap_or_default();
                        let interface = msg.interface().map(|i| i.to_string()).unwrap_or_default();
                        let member = msg.member().map(|m| m.to_string()).unwrap_or_default();
                        if interface == "org.freedesktop.login1.Manager" && member == "PrepareForSleep" {
                            if let Ok(body) = msg.body::<(bool,)>() { let _ = tx.send(Event::PrepareForSleep(body.0)); }
                        } else if interface == "org.freedesktop.login1.Session" && (member == "Lock" || member == "Unlock") {
                            if Some(path.as_str()) == session_path.as_ref().map(|p| p.as_str()) {
                                let _ = tx.send(if member == "Lock" { Event::Lock } else { Event::Unlock });
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        })
    }

    pub fn inhibit_sleep(&self) -> anyhow::Result<OwnedFd> {
        // Inhibit("sleep", "hypridle", "Hypridle wants to delay sleep until it's before_sleep handling is done.", "delay")
        let fd: OwnedFd = self.manager.call("Inhibit", &("sleep", "hypridle", "Hypridle delay", "delay"))?;
        Ok(fd)
    }
}

#[derive(Debug, Clone)]
pub enum Event { PrepareForSleep(bool), Lock, Unlock }


