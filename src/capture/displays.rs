use std::env;

use anyhow::Result;
use image::math::Rect;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_output::WlOutput, wl_registry},
};
use wayland_protocols::xdg::xdg_output::zv1::client::{
    zxdg_output_manager_v1::ZxdgOutputManagerV1,
    zxdg_output_v1::{self, ZxdgOutputV1},
};
use x11rb::{
    connection::Connection as _,
    protocol::{randr::ConnectionExt as _, xproto::ConnectionExt as _},
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Bounds {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Bounds {
    fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: i64::from(x),
            top: i64::from(y),
            right: i64::from(x) + i64::from(width),
            bottom: i64::from(y) + i64::from(height),
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn contains(self, (x, y): (i64, i64)) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }
}

pub(super) struct DesktopLayout {
    displays: Vec<Bounds>,
    bounds: Bounds,
    pointer: Option<(i64, i64)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum DisplaySelection {
    FullImage,
    AtPointer(Rect),
    Choose(Vec<Rect>),
}

impl DesktopLayout {
    pub(super) fn read() -> Option<Self> {
        if env::var_os("WAYLAND_SOCKET").is_some() {
            // The inherited connection belongs to winit. Opening it here would consume it.
            return None;
        }
        if env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
            || env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
        {
            read_wayland().ok().flatten()
        } else {
            read_x11().ok()
        }
    }

    pub(super) fn selection(&self, (width, height): (u32, u32)) -> Option<DisplaySelection> {
        let mut displays = self.displays.clone();
        displays
            .sort_unstable_by_key(|bounds| (bounds.left, bounds.top, bounds.right, bounds.bottom));
        displays.dedup();
        let desktop = self.bounds;
        let desktop_width = (desktop.right - desktop.left) as f64;
        let desktop_height = (desktop.bottom - desktop.top) as f64;
        if desktop_width <= 0.0 || desktop_height <= 0.0 {
            return None;
        }
        if displays.len() < 2 {
            return (displays == [desktop]).then_some(DisplaySelection::FullImage);
        }
        let scale_x = f64::from(width) / desktop_width;
        let scale_y = f64::from(height) / desktop_height;
        // Some portals already return one output. Split an image only when its
        // dimensions match the desktop bounds at a uniform scale, within rounding.
        if scale_x < 1.0
            || scale_y < 1.0
            || (scale_x - scale_y).abs() * desktop_width.min(desktop_height) > 1.0
        {
            return None;
        }

        let to_x = |x| ((x - desktop.left) as f64 * scale_x).round() as u32;
        let to_y = |y| ((y - desktop.top) as f64 * scale_y).round() as u32;
        let mut regions = Vec::with_capacity(displays.len());
        let mut at_pointer = None;
        for display in displays {
            if display.right <= display.left
                || display.bottom <= display.top
                || !desktop.contains((display.left, display.top))
                || !desktop.contains((display.right - 1, display.bottom - 1))
            {
                return None;
            }
            let x = to_x(display.left);
            let y = to_y(display.top);
            let region = Rect {
                x,
                y,
                width: to_x(display.right) - x,
                height: to_y(display.bottom) - y,
            };
            if self
                .pointer
                .is_some_and(|pointer| display.contains(pointer))
            {
                at_pointer = Some(region);
            }
            regions.push(region);
        }
        Some(match at_pointer {
            Some(region) => DisplaySelection::AtPointer(region),
            None => DisplaySelection::Choose(regions),
        })
    }
}

fn read_x11() -> Result<DesktopLayout> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let pointer = connection.query_pointer(root)?.reply().ok();
    let geometry = connection.get_geometry(root)?.reply()?;
    let displays = connection
        .randr_get_monitors(root, true)?
        .reply()?
        .monitors
        .into_iter()
        .map(|monitor| {
            Bounds::new(
                monitor.x.into(),
                monitor.y.into(),
                monitor.width.into(),
                monitor.height.into(),
            )
        })
        .collect();
    Ok(DesktopLayout {
        displays,
        bounds: Bounds::new(0, 0, geometry.width.into(), geometry.height.into()),
        pointer: pointer
            .filter(|pointer| pointer.same_screen)
            .map(|pointer| (pointer.root_x.into(), pointer.root_y.into())),
    })
}

fn read_wayland() -> Result<Option<DesktopLayout>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<WaylandOutputs>(&connection)?;
    let handle = queue.handle();
    let manager: ZxdgOutputManagerV1 = globals.bind(&handle, 1..=2, ())?;
    let mut outputs = WaylandOutputs(Vec::new());
    for global in globals.contents().clone_list() {
        if global.interface == WlOutput::interface().name {
            let output: WlOutput = globals.registry().bind(global.name, 1, &handle, ());
            manager.get_xdg_output(&output, &handle, outputs.0.len());
            outputs.0.push(WaylandOutput::default());
        }
    }
    queue.roundtrip(&mut outputs)?;

    // Wayland reports global logical geometry, including rotated or scaled displays.
    let displays: Option<Vec<_>> = outputs
        .0
        .into_iter()
        .map(|output| {
            let (x, y) = output.position?;
            let (width, height) = output.size?;
            Some(Bounds::new(x, y, width, height))
        })
        .collect();
    Ok(displays.and_then(|displays| {
        let bounds = displays.iter().copied().reduce(Bounds::union)?;
        Some(DesktopLayout {
            displays,
            bounds,
            pointer: None,
        })
    }))
}

#[derive(Default)]
struct WaylandOutput {
    position: Option<(i32, i32)>,
    size: Option<(i32, i32)>,
}

struct WaylandOutputs(Vec<WaylandOutput>);
wayland_client::delegate_noop!(WaylandOutputs: ignore WlOutput);
wayland_client::delegate_noop!(WaylandOutputs: ZxdgOutputManagerV1);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for WaylandOutputs {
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

impl Dispatch<ZxdgOutputV1, usize> for WaylandOutputs {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let output = &mut state.0[*index];
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => output.position = Some((x, y)),
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                output.size = Some((width, height))
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_display_containing_the_pointer_at_a_shared_edge() {
        let layout = DesktopLayout {
            displays: vec![
                Bounds::new(0, 0, 1920, 1080),
                Bounds::new(1920, 0, 1280, 1024),
            ],
            bounds: Bounds::new(0, 0, 3200, 1080),
            pointer: Some((1920, 500)),
        };
        assert_eq!(
            layout.selection((3200, 1080)),
            Some(DisplaySelection::AtPointer(Rect {
                x: 1920,
                y: 0,
                width: 1280,
                height: 1024
            }))
        );
    }

    #[test]
    fn maps_offset_displays_in_a_fractionally_scaled_desktop_image() {
        let layout = DesktopLayout {
            displays: vec![
                Bounds::new(0, 0, 1600, 900),
                Bounds::new(-800, 100, 800, 1000),
            ],
            bounds: Bounds::new(-800, 0, 2400, 1100),
            pointer: None,
        };
        assert_eq!(
            layout.selection((3600, 1650)),
            Some(DisplaySelection::Choose(vec![
                Rect {
                    x: 0,
                    y: 150,
                    width: 1200,
                    height: 1500
                },
                Rect {
                    x: 1200,
                    y: 0,
                    width: 2400,
                    height: 1350
                },
            ]))
        );
        assert_eq!(layout.selection((2400, 1350)), None);
    }

    #[test]
    fn uses_the_full_image_for_one_display_or_mirrored_displays() {
        let bounds = Bounds::new(0, 0, 1920, 1080);
        for displays in [vec![bounds], vec![bounds, bounds]] {
            let layout = DesktopLayout {
                displays,
                bounds,
                pointer: None,
            };
            assert_eq!(
                layout.selection((1920, 1080)),
                Some(DisplaySelection::FullImage)
            );
        }
    }
}
