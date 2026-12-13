//! One place to build HTTP agents: system CA store (via the native-certs feature) and HTTPS_PROXY support.
use std::time::Duration;

pub fn agent(base: &str) -> ureq::Agent {
    let local = base.contains("://127.0.0.1") || base.contains("://localhost") || base.contains("://[::1]");
    let mut b = ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).user_agent(concat!("dnd-tunes/", env!("CARGO_PKG_VERSION")));
    if !local {
        b = b.try_proxy_from_env(true);
    }
    b.build()
}
