//! GTK'nın yapamadığı iki iş: etkin ekranı değiştirmek ve fareyi taşımak.
//! İkisi de desteklenmeyen masaüstünde sessizce atlanır.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde_json::{Value, json};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

fn niri(request: &Value) -> Option<Value> {
    let mut socket = UnixStream::connect(std::env::var_os("NIRI_SOCKET")?).ok()?;
    let limit = Some(Duration::from_millis(300));
    socket.set_read_timeout(limit).ok()?;
    socket.set_write_timeout(limit).ok()?;
    writeln!(socket, "{request}").ok()?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// niri klavyeyi yalnızca etkin ekrana verir. Balon başka ekranda açılacaksa yazılanlar
/// alttaki pencereye gitmesin diye o ekranı etkinleştirir. Balon açılmadan önce bitmelidir:
/// niri bu sırada panellerin klavye odağını sıfırlar.
pub fn activate_monitor(name: &str) {
    let Some(reply) = niri(&json!("FocusedOutput")) else { return };
    // Zaten etkinse dokunma, çünkü niri fareyi ekranın ortasına taşır.
    if reply["Ok"]["FocusedOutput"]["name"] != name {
        niri(&json!({ "Action": { "FocusMonitor": { "output": name } } }));
    }
}

struct Client;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Client {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Client: ignore ZwlrVirtualPointerManagerV1);
delegate_noop!(Client: ignore ZwlrVirtualPointerV1);

/// Fareyi masaüstündeki `at` noktasına taşır. `desktop` bütün ekranları kapsayan
/// dikdörtgendir (x, y, en, boy). Wayland'de uygulamalar fareyi taşıyamaz, bunun için bir
/// anlığına sanal fare takılır. Tek ekrana bağlanmaz: öyle olunca niri döndürülmüş
/// ekranlarda koordinatları da döndürüyor.
pub fn move_pointer(at: (f64, f64), desktop: (i32, i32, i32, i32)) -> Option<()> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<Client>(&connection).ok()?;
    let handle = queue.handle();
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&handle, 1..=1, ()).ok()?;

    let (left, top, width, height) = desktop;
    let offset = |v: f64, start: i32, len: i32| {
        (v - start as f64).round().clamp(0.0, (len - 1).max(0) as f64) as u32
    };
    let (x, y) = (offset(at.0, left, width), offset(at.1, top, height));
    let pointer = manager.create_virtual_pointer(None, &handle, ());
    pointer.motion_absolute(0, x, y, width as u32, height as u32);
    pointer.frame();
    queue.roundtrip(&mut Client).ok()?;
    pointer.destroy();
    connection.flush().ok()
}
