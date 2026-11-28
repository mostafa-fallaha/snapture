//! One notification sender and clipboard owner for captures in this desktop session.
use std::{
    env,
    io::{BufRead, BufReader, IsTerminal, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, bail};
use arboard::Clipboard;
use futures_util::StreamExt;
use url::Url;
use zbus::{Connection, MessageStream, Proxy, connection::Builder, fdo};

use super::{clipboard, notification};

const BUS_NAME: &str = "io.github.mostafa_fallaha.Snapture.Captures";
const OBJECT_PATH: &str = "/io/github/mostafa_fallaha/Snapture/Captures";
pub const SERVICE_ARG: &str = "--capture-service";

struct Captures {
    executable: PathBuf,
    clipboard: Option<Clipboard>,
}

#[zbus::interface(name = "io.github.mostafa_fallaha.Snapture.Captures")]
impl Captures {
    async fn publish(
        &mut self,
        uri: &str,
        saved: bool,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        let path = Url::parse(uri)
            .ok()
            .and_then(|url| url.to_file_path().ok())
            .ok_or_else(|| fdo::Error::InvalidArgs("expected a local file URI".into()))?;
        let copy = tokio::task::block_in_place(|| -> Result<()> {
            let image = image::ImageReader::open(&path)?
                .with_guessed_format()?
                .decode()?
                .into_rgba8();
            let clipboard = match &mut self.clipboard {
                Some(clipboard) => clipboard,
                slot @ None => slot.insert(Clipboard::new()?),
            };
            clipboard::set_image(clipboard, image)?;
            Ok(())
        });

        if saved {
            // The saved image remains editable even when clipboard access fails.
            if let Err(err) =
                notification::show(connection, uri, path, &self.executable, copy.is_ok()).await
            {
                eprintln!("snapture: notification unavailable: {err}");
            }
        }
        copy.map_err(|err| fdo::Error::Failed(format!("could not copy screenshot: {err}")))
    }
}

pub async fn publish(uri: &str, saved: bool) -> Result<()> {
    let connection = Connection::session().await?;
    let proxy = Proxy::new(&connection, BUS_NAME, OBJECT_PATH, BUS_NAME).await?;
    let args = (uri, saved);
    match proxy.call("Publish", &args).await {
        Err(zbus::Error::MethodError(name, _, _))
            if name == "org.freedesktop.DBus.Error.ServiceUnknown"
                || name == "org.freedesktop.DBus.Error.NameHasNoOwner" =>
        {
            start_service()?;
            proxy.call("Publish", &args).await?
        }
        result => result?,
    }
    Ok(())
}

fn start_service() -> Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command
        .arg(SERVICE_ARG)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    if !std::io::stderr().is_terminal() {
        command.stderr(Stdio::null());
    }
    let mut child = command
        .spawn()
        .context("starting the Snapture capture service")?;
    let mut ready = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut ready)?;
    if ready.trim_end() != "ready" {
        bail!("capture service failed to start ({})", child.wait()?);
    }
    Ok(())
}

pub async fn serve() -> Result<()> {
    let result = Builder::session()?
        .allow_name_replacements(false)
        .replace_existing_names(false)
        .serve_at(
            OBJECT_PATH,
            Captures {
                executable: env::current_exe()?,
                clipboard: None,
            },
        )?
        .name(BUS_NAME)?
        .build()
        .await;
    let connection = match result {
        Ok(connection) => Some(connection),
        // A concurrent launcher registered the service first.
        Err(zbus::Error::NameTaken) => None,
        Err(err) => return Err(err.into()),
    };
    writeln!(std::io::stdout().lock(), "ready")?;
    if let Some(connection) = connection {
        let mut messages = MessageStream::from(&connection);
        while let Some(Ok(_)) = messages.next().await {}
    }
    Ok(())
}
