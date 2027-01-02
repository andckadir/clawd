//! İnternet var mı? Aracın konuştuğu sunucuya bağlanmayı dener, hiçbir şey göndermez.
//! Modem açık ama internet yoksa masaüstü bunu dakikalarca fark etmeyebilir, bu ise hemen görür.

use std::time::Duration;

use gtk4::gio::prelude::*;
use gtk4::{gio, glib};

use crate::config::Backend;

const TIMEOUT: Duration = Duration::from_secs(6);

pub async fn reachable(backend: Backend) -> bool {
    let host = match backend {
        Backend::Claude => "api.anthropic.com",
        Backend::Antigravity => "cloudcode-pa.googleapis.com",
    };
    let client = gio::SocketClient::new();
    let attempt = client.connect_to_host_future(host, 443);
    matches!(glib::future_with_timeout(TIMEOUT, attempt).await, Ok(Ok(_)))
}

/// Ağ kartı da mı kapalı? Öyleyse aracın hata vermesini beklemeye gerek yoktur.
pub fn is_unplugged() -> bool {
    !gio::NetworkMonitor::default().is_network_available()
}
