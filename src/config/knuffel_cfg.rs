use knuffel::{decode, traits::DecodeScalar, ast::SpannedNode};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct General {
    pub lock_cmd: Option<String>,
    pub unlock_cmd: Option<String>,
    pub on_lock_cmd: Option<String>,
    pub on_unlock_cmd: Option<String>,
    pub before_sleep_cmd: Option<String>,
    pub after_sleep_cmd: Option<String>,
    pub ignore_dbus_inhibit: bool,
    pub ignore_systemd_inhibit: bool,
    pub ignore_wayland_inhibit: bool,
    pub inhibit_sleep: InhibitMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InhibitMode { None, Normal, Auto, WaitUntilLocked }

impl Default for General {
    fn default() -> Self {
        Self {
            lock_cmd: None,
            unlock_cmd: None,
            on_lock_cmd: None,
            on_unlock_cmd: None,
            before_sleep_cmd: None,
            after_sleep_cmd: None,
            ignore_dbus_inhibit: false,
            ignore_systemd_inhibit: false,
            ignore_wayland_inhibit: false,
            inhibit_sleep: InhibitMode::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Listener {
    pub timeout: u64,
    pub on_timeout: Option<String>,
    pub on_resume: Option<String>,
    pub ignore_inhibit: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RootConfig {
    pub general: General,
    pub listeners: Vec<Listener>,
}

impl<'a> DecodeScalar<'a> for InhibitMode {
    fn raw_decode(s: &str) -> Result<Self, knuffel::errors::DecodeError> {
        Ok(match s {
            "none" => InhibitMode::None,
            "normal" => InhibitMode::Normal,
            "auto" => InhibitMode::Auto,
            "wait-until-locked" => InhibitMode::WaitUntilLocked,
            _ => return Err(knuffel::errors::DecodeError::with_message("invalid inhibit-sleep value")),
        })
    }
}

pub fn load_from_file(path: &Path) -> anyhow::Result<RootConfig> {
    let text = std::fs::read_to_string(path)?;
    load_from_str(&text)
}

pub fn load_from_str(text: &str) -> anyhow::Result<RootConfig> {
    let doc = decode::document(text)?;
    let mut cfg = RootConfig::default();

    for node in &doc.nodes {
        match node.name.as_ref() {
            "general" => {
                let mut g = General::default();
                for e in &node.entries {
                    if let knuffel::ast::Entry::Property(p) = e {
                        let key = p.name.as_ref();
                        let val = p.value.as_dotted().and_then(|d| d.as_string()).map(|s| s.to_string());
                        match key {
                            "lock-cmd" => g.lock_cmd = val,
                            "unlock-cmd" => g.unlock_cmd = val,
                            "on-lock-cmd" => g.on_lock_cmd = val,
                            "on-unlock-cmd" => g.on_unlock_cmd = val,
                            "before-sleep-cmd" => g.before_sleep_cmd = val,
                            "after-sleep-cmd" => g.after_sleep_cmd = val,
                            "ignore-dbus-inhibit" => g.ignore_dbus_inhibit = as_bool(&p.value)?,
                            "ignore-systemd-inhibit" => g.ignore_systemd_inhibit = as_bool(&p.value)?,
                            "ignore-wayland-inhibit" => g.ignore_wayland_inhibit = as_bool(&p.value)?,
                            "inhibit-sleep" => g.inhibit_sleep = as_scalar::<InhibitMode>(&p.value)?,
                            _ => {}
                        }
                    }
                }
                cfg.general = g;
            }
            "listener" => {
                let mut l = Listener { timeout: 0, on_timeout: None, on_resume: None, ignore_inhibit: false };
                for e in &node.entries {
                    if let knuffel::ast::Entry::Property(p) = e {
                        let key = p.name.as_ref();
                        match key {
                            "timeout" => l.timeout = as_scalar::<u64>(&p.value)?,
                            "on-timeout" => l.on_timeout = p.value.as_dotted().and_then(|d| d.as_string()).map(|s| s.to_string()),
                            "on-resume" => l.on_resume = p.value.as_dotted().and_then(|d| d.as_string()).map(|s| s.to_string()),
                            "ignore-inhibit" => l.ignore_inhibit = as_bool(&p.value)?,
                            _ => {}
                        }
                    }
                }
                if l.timeout == 0 { anyhow::bail!("listener: timeout must be > 0"); }
                cfg.listeners.push(l);
            }
            _ => {}
        }
    }

    if cfg.listeners.is_empty() { anyhow::bail!("no listeners configured") }
    Ok(cfg)
}

fn as_scalar<T: DecodeScalar<'static>>(v: &knuffel::ast::Value) -> anyhow::Result<T> {
    let s = v.as_dotted().and_then(|d| d.as_string()).ok_or_else(|| anyhow::anyhow!("expected scalar"))?;
    Ok(T::raw_decode(s)? )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_minimal_config() {
        let kdl = r#"
general {
  inhibit-sleep "auto"
}
listener { timeout 150 on-timeout "echo idle" on-resume "echo resume" }
"#;
        let cfg = load_from_str(kdl).expect("parse");
        assert_eq!(cfg.listeners.len(), 1);
        assert_eq!(cfg.listeners[0].timeout, 150);
        assert_eq!(cfg.general.ignore_dbus_inhibit, false);
    }

    #[test]
    fn parse_multiple_listeners() {
        let kdl = r#"
general { inhibit-sleep "none" }
listener { timeout 10 on-timeout "a" }
listener { timeout 20 on-resume "b" ignore-inhibit true }
"#;
        let cfg = load_from_str(kdl).expect("parse");
        assert_eq!(cfg.listeners.len(), 2);
        assert_eq!(cfg.listeners[1].timeout, 20);
        assert!(cfg.listeners[1].ignore_inhibit);
        assert!(cfg.listeners[0].on_resume.is_none());
    }

    #[test]
    fn invalid_without_listeners() {
        let kdl = r#"general { inhibit-sleep "normal" }"#;
        assert!(load_from_str(kdl).is_err());
    }
}

fn as_bool(v: &knuffel::ast::Value) -> anyhow::Result<bool> {
    let s = v.as_dotted().and_then(|d| d.as_string()).ok_or_else(|| anyhow::anyhow!("expected bool"))?;
    Ok(match s {
        "true" | "1" => true,
        "false" | "0" => false,
        _ => anyhow::bail!("expected bool"),
    })
}


