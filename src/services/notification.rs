use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use zbus::{Connection, Proxy, zvariant::Value};

const INTERFACE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
pub(crate) const ACTIVATION_ENV: &str = "SNAPTURE_ACTIVATION_TOKEN";

pub async fn show(
    connection: &Connection,
    uri: &str,
    path: PathBuf,
    executable: &Path,
    copied: bool,
) -> Result<()> {
    let server = Proxy::new(connection, INTERFACE, PATH, INTERFACE).await?;
    let capabilities = server.call_method("GetCapabilities", &()).await?;
    let actions_supported = capabilities
        .body()
        .deserialize::<Vec<String>>()?
        .iter()
        .any(|cap| cap == "actions");

    // IDs belong to one server instance. Its replacement may reuse them.
    let owner = capabilities
        .header()
        .sender()
        .context("missing notification server name")?
        .to_owned();
    let server = Proxy::new(connection, owner, PATH, INTERFACE).await?;
    let mut actions = Vec::new();
    let mut listeners = None;
    if actions_supported {
        actions.extend(["default", "Open in Snapture"]);
        // Subscribe before Notify so even an immediate click is delivered in order.
        listeners = Some((
            server.receive_all_signals().await?,
            server.receive_owner_changed().await?,
        ));
    }
    let body = match (copied, actions_supported) {
        (true, true) => "Copied to clipboard. Click to edit in Snapture.",
        (false, true) => "Saved to Screenshots/Snapture. Click to edit in Snapture.",
        (true, false) => "Saved to Screenshots/Snapture and copied to clipboard.",
        (false, false) => "Saved to Screenshots/Snapture.",
    };
    let hints = HashMap::from([
        ("desktop-entry", Value::from("snapture")),
        ("image-path", Value::from(uri)),
    ]);
    let id: u32 = server
        .call(
            "Notify",
            &(
                "Snapture",
                0u32,
                "camera-photo",
                "Screenshot captured",
                body,
                actions,
                hints,
                -1i32,
            ),
        )
        .await?;

    if let Some((mut signals, mut owner_changes)) = listeners {
        let executable = executable.to_owned();
        tokio::spawn(async move {
            let mut token = None;
            loop {
                let signal = tokio::select! {
                    message = signals.next() => match message {
                        Some(message) => message,
                        None => break,
                    },
                    _ = owner_changes.next() => break,
                };
                match CaptureEvent::from_signal(id, &signal) {
                    Some(CaptureEvent::Token(value)) => token = Some(value),
                    Some(CaptureEvent::Open) => {
                        if let Err(err) = open_editor(&executable, &path, token) {
                            eprintln!("snapture: could not open editor: {err}");
                        }
                        break;
                    }
                    Some(CaptureEvent::Closed) => break,
                    None => {}
                }
            }
        });
    }
    Ok(())
}

#[derive(Debug, PartialEq)]
enum CaptureEvent {
    Token(String),
    Open,
    Closed,
}

impl CaptureEvent {
    fn from_signal(id: u32, signal: &zbus::Message) -> Option<Self> {
        let body = signal.body();
        match signal.header().member()?.as_str() {
            "ActivationToken" => {
                let (event_id, token) = body.deserialize::<(u32, String)>().ok()?;
                (event_id == id).then_some(Self::Token(token))
            }
            "ActionInvoked" => {
                let (event_id, action) = body.deserialize::<(u32, &str)>().ok()?;
                (event_id == id && action == "default").then_some(Self::Open)
            }
            "NotificationClosed" => {
                let (event_id, _) = body.deserialize::<(u32, u32)>().ok()?;
                (event_id == id).then_some(Self::Closed)
            }
            _ => None,
        }
    }
}

fn open_editor(executable: &Path, path: &Path, token: Option<String>) -> Result<()> {
    let mut editor = tokio::process::Command::new(executable);
    editor.arg(path).env_remove(ACTIVATION_ENV);
    if let Some(token) = token {
        editor.env(ACTIVATION_ENV, token);
    }
    let mut child = editor.spawn()?;
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_matching_capture_receives_a_click_token_or_close() {
        let signal = |member| zbus::Message::signal(PATH, INTERFACE, member).unwrap();
        for (message, expected) in [
            (
                signal("ActivationToken").build(&(31u32, "token")).unwrap(),
                Some(CaptureEvent::Token("token".into())),
            ),
            (
                signal("ActionInvoked").build(&(31u32, "default")).unwrap(),
                Some(CaptureEvent::Open),
            ),
            (
                signal("NotificationClosed").build(&(31u32, 2u32)).unwrap(),
                Some(CaptureEvent::Closed),
            ),
            (
                signal("ActionInvoked").build(&(31u32, "other")).unwrap(),
                None,
            ),
        ] {
            assert_eq!(CaptureEvent::from_signal(31, &message), expected);
            assert_eq!(CaptureEvent::from_signal(30, &message), None);
        }
    }
}
