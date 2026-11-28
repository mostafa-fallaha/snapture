//! Verify cold-start races on a private bus. No desktop or notification server is needed.
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

struct TestProcess(Child);

impl Drop for TestProcess {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl TestProcess {
    fn start(command: &mut Command) -> Self {
        Self(command.stdout(Stdio::piped()).spawn().unwrap())
    }

    fn read_line(&mut self) -> String {
        let mut line = String::new();
        BufReader::new(self.0.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert!(!line.is_empty());
        line.trim_end().to_string()
    }
}

#[test]
fn concurrent_launchers_keep_the_original_notification_sender() {
    let mut bus = TestProcess::start(Command::new("dbus-daemon").args([
        "--session",
        "--nofork",
        "--print-address=1",
    ]));
    let address = bus.read_line();
    let helper = || {
        TestProcess::start(
            Command::new(env!("CARGO_BIN_EXE_snapture"))
                .arg("--capture-service")
                .env("DBUS_SESSION_BUS_ADDRESS", &address),
        )
    };
    let mut first = helper();
    assert_eq!(first.read_line(), "ready");
    let mut contenders = [helper(), helper()];
    for child in &mut contenders {
        assert_eq!(child.read_line(), "ready");
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let owner_pid = runtime.block_on(async {
        let connection = zbus::connection::Builder::address(address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        let bus = zbus::fdo::DBusProxy::new(&connection).await.unwrap();
        bus.get_connection_unix_process_id(
            "io.github.mostafa_fallaha.Snapture.Captures"
                .try_into()
                .unwrap(),
        )
        .await
        .unwrap()
    });
    assert_eq!(owner_pid, first.0.id());
}
