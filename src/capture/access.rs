//! Some desktops require a parent window to present the screenshot permission dialog.
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::Arc, task::Context};

use ashpd::WindowIdentifier;
use eframe::egui;
use futures_util::{
    FutureExt,
    future::LocalBoxFuture,
    task::{ArcWake, waker_ref},
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use tokio::runtime::Runtime;

use super::portal::request_screenshot;
use crate::{
    error::{AppResult, SnaptureError},
    ui::theme,
};

type Capture = AppResult<Option<PathBuf>>;

pub(super) fn request_with_window(runtime: &Runtime) -> Capture {
    let result = Rc::new(Cell::new(Ok(None)));
    let output = Rc::clone(&result);
    let runtime = runtime.handle().clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("snapture")
            .with_title("Snapture screenshot access")
            .with_inner_size([380., 150.])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Snapture",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(AccessWindow {
                runtime,
                stage: Stage::Mapping,
                output,
                repaint: Arc::new(Repaint(cc.egui_ctx.clone())),
            }))
        }),
    )
    .map_err(|e| {
        SnaptureError::Message(format!("could not open Snapture’s permission window: {e}"))
    })?;
    result.replace(Ok(None))
}

enum Stage {
    Mapping,
    Identify,
    Focus,
    Clear,
    Waiting(LocalBoxFuture<'static, Capture>),
    Failed(String),
}

struct Repaint(egui::Context);

impl ArcWake for Repaint {
    fn wake_by_ref(this: &Arc<Self>) {
        this.0.request_repaint();
    }
}

struct AccessWindow {
    runtime: tokio::runtime::Handle,
    stage: Stage,
    output: Rc<Cell<Capture>>,
    repaint: Arc<Repaint>,
}

impl eframe::App for AccessWindow {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        match &mut self.stage {
            Stage::Mapping => {
                // eframe maps the native toplevel after the first frame.
                self.stage = Stage::Identify;
                ctx.request_repaint();
            }
            Stage::Focus => {
                if ctx.input(|i| i.focused) {
                    self.stage = Stage::Clear;
                    ctx.request_repaint();
                } else {
                    egui::CentralPanel::default().frame(theme::central_frame()).show(ctx, |ui| {
                        ui.heading("Screenshot access");
                        ui.label("Bring Snapture into focus to open your desktop’s permission prompt.");
                        ui.horizontal(|ui| {
                            if ui.button("Request access").clicked() {
                                self.stage = Stage::Clear;
                                ctx.request_repaint();
                            }
                            if ui.button("Cancel").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
                }
            }
            Stage::Clear => {
                // Keep the toplevel mapped for the modal dialog, but remove our
                // controls from the desktop image before asking for the snapshot.
                self.stage = Stage::Waiting(request_screenshot(None).boxed_local());
                ctx.request_repaint();
            }
            Stage::Identify => {
                let parent = match (frame.window_handle(), frame.display_handle()) {
                    (Ok(window), Ok(display)) => {
                        self.runtime.block_on(WindowIdentifier::from_raw_handle(
                            &window.as_raw(),
                            Some(&display.as_raw()),
                        ))
                    }
                    _ => None,
                };
                self.stage = if parent.is_some() || ctx.input(|i| i.focused) {
                    Stage::Waiting(request_screenshot(parent).boxed_local())
                } else {
                    // Without Wayland window export, let the user focus Snapture
                    // so the desktop can associate a system-modal prompt with it.
                    Stage::Focus
                };
                ctx.request_repaint();
            }
            Stage::Waiting(request) => {
                let _entered = self.runtime.enter();
                let waker = waker_ref(&self.repaint);
                if let std::task::Poll::Ready(result) =
                    request.as_mut().poll(&mut Context::from_waker(&waker))
                {
                    self.stage = match &result {
                        Err(error) => Stage::Failed(error.to_string()),
                        Ok(_) => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            Stage::Mapping
                        }
                    };
                    self.output.set(result);
                    ctx.request_repaint();
                }
            }
            Stage::Failed(message) => {
                egui::CentralPanel::default()
                    .frame(theme::central_frame())
                    .show(ctx, |ui| {
                        ui.heading("Screenshot unavailable");
                        ui.label(message.as_str());
                        if ui.button("Close").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
            }
        }
    }
}
