use tracing_subscriber::{fmt, EnvFilter};

pub fn init(quiet: bool, verbose: bool) {
    if quiet {
        let _ = fmt().with_env_filter(EnvFilter::new("off")).try_init();
        return;
    }

    let filter = if verbose { "trace" } else { "info" };
    let _ = fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter)))
        .try_init();
}


