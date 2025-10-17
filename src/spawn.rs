use std::process::Command;
use tracing::{error, info};

pub fn spawn_shell(cmd: &str) {
    if cmd.trim().is_empty() { return; }
    info!("Executing: {}", cmd);
    match Command::new("/bin/sh").arg("-c").arg(cmd).spawn() {
        Ok(child) => {
            info!(pid = child.id(), "Process created");
        }
        Err(e) => {
            error!(error = %e, "Failed to spawn");
        }
    }
}


