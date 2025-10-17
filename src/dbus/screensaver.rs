//! Minimal types and stubs for org.freedesktop.ScreenSaver provider.
// zbus interface generation disabled for portability in this scaffold.
use crossbeam_channel::Sender;

#[derive(Default)]
pub struct CookieRegistry {
    next: u32,
    pub cookies: Vec<(u32, String, String, String)>, // (id, app, reason, owner)
}

impl CookieRegistry {
    pub fn new() -> Self { Self { next: 1337, cookies: Vec::new() } }
    pub fn grant(&mut self, app: String, reason: String, owner: String) -> u32 {
        let id = self.next; self.next += 1;
        self.cookies.push((id, app, reason, owner));
        id
    }
    pub fn revoke(&mut self, id: u32) -> bool {
        if let Some(idx) = self.cookies.iter().position(|(cid, ..)| *cid == id) { self.cookies.remove(idx); true } else { false }
    }
    pub fn revoke_owner(&mut self, owner: &str) -> bool {
        let before = self.cookies.len();
        self.cookies.retain(|(_, _, _, o)| o != owner);
        self.cookies.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_grant_revoke() {
        let mut cr = CookieRegistry::new();
        let a = cr.grant("app".into(), "why".into(), "owner1".into());
        let b = cr.grant("app2".into(), "why2".into(), "owner2".into());
        assert!(cr.revoke(a));
        assert!(!cr.revoke(a));
        assert!(cr.revoke_owner("owner2"));
        assert!(!cr.revoke_owner("owner3"));
    }
}

pub struct ScreenSaverService {
    pub cookies: std::sync::Mutex<CookieRegistry>,
    pub tx: Sender<ScreenEvent>,
}

impl ScreenSaverService {
    pub fn new(tx: Sender<ScreenEvent>) -> Self { Self { cookies: std::sync::Mutex::new(CookieRegistry::new()), tx } }
}

impl ScreenSaverService {
    #[allow(non_snake_case)]
    fn Inhibit(&self, application: &str, reason: &str) -> u32 {
        let mut guard = self.cookies.lock().unwrap();
        let id = guard.grant(application.to_string(), reason.to_string(), String::from("owner"));
        let _ = self.tx.send(ScreenEvent::InhibitAdded);
        id
    }
    #[allow(non_snake_case)]
    fn UnInhibit(&self, cookie: u32) {
        let mut guard = self.cookies.lock().unwrap();
        if guard.revoke(cookie) { let _ = self.tx.send(ScreenEvent::InhibitRemoved); }
    }
}

#[derive(Debug, Clone)]
pub enum ScreenEvent { InhibitAdded, InhibitRemoved }


