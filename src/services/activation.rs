//! Apply the notification click's activation token to the actual eframe window.
use anyhow::Result;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_surface::WlSurface},
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use x11rb::{
    protocol::xproto::{ClientMessageEvent, ConnectionExt, EventMask, PropMode},
    wrapper::ConnectionExt as _,
};

use super::notification::ACTIVATION_ENV;

pub fn apply_to_editor(window: &eframe::CreationContext<'_>) -> Result<()> {
    let Ok(token) = std::env::var(ACTIVATION_ENV) else {
        return Ok(());
    };
    let window_handle = window.window_handle()?;
    match window_handle.as_raw() {
        RawWindowHandle::Wayland(surface) => {
            let display_handle = window.display_handle()?;
            if let RawDisplayHandle::Wayland(display) = display_handle.as_raw() {
                // SAFETY: eframe lends both handles from this live window. The guest
                // backend and surface below are dropped before those borrows expire.
                let (backend, id) = unsafe {
                    (
                        Backend::from_foreign_display(display.display.as_ptr().cast()),
                        ObjectId::from_ptr(
                            WlSurface::interface(),
                            surface.surface.as_ptr().cast(),
                        )?,
                    )
                };
                let connection = Connection::from_backend(backend);
                let surface = WlSurface::from_id(&connection, id)?;
                let (globals, queue) = registry_queue_init::<Activation>(&connection)?;
                let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ())?;
                activation.activate(token, &surface);
                activation.destroy();
                connection.flush()?;
            }
        }
        RawWindowHandle::Xlib(handle) => activate_x11(handle.window.try_into()?, &token)?,
        RawWindowHandle::Xcb(handle) => activate_x11(handle.window.get(), &token)?,
        _ => {}
    }
    Ok(())
}

struct Activation;
wayland_client::delegate_noop!(Activation: XdgActivationV1);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Activation {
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

fn activate_x11(window: u32, token: &str) -> Result<()> {
    let (conn, _) = x11rb::connect(None)?;
    let atom = |name: &[u8]| -> Result<u32> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
    conn.change_property8(
        PropMode::REPLACE,
        window,
        atom(b"_NET_STARTUP_ID")?,
        atom(b"UTF8_STRING")?,
        token.as_bytes(),
    )?
    .check()?;

    let timestamp = token
        .rsplit_once("_TIME")
        .and_then(|(_, time)| time.parse().ok())
        .unwrap_or(0);
    let event = ClientMessageEvent::new(
        32,
        window,
        atom(b"_NET_ACTIVE_WINDOW")?,
        [1, timestamp, 0, 0, 0],
    );
    let root = conn.get_geometry(window)?.reply()?.root;
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )?
    .check()?;
    Ok(())
}
