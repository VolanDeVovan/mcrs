use std::io::Write;
use std::os::unix::net::UnixListener;
use std::time::Duration;
use std::time::Instant;

use crate::support::Sandbox;
use crate::support::alive;
use crate::support::kill;
use crate::support::parent;

#[test]
fn an_idle_run_is_stopped_and_the_next_command_says_so() {
    let sandbox = Sandbox::new("idle");
    sandbox.ok(&["build", "server"]);
    let started = sandbox.ok(&["start", "server", "--idle", "1s"]);
    let id = started["id"].as_str().unwrap();
    let ended = sandbox.ended_within(id, Duration::from_secs(5));
    assert_eq!(ended["reason"], "idle");
    assert!(!alive(&started["pid"]), "the idle game still runs");
    let told = sandbox.fail(&["cmd", id, "list"]);
    assert!(
        told.error.contains("was stopped after 1 s idle"),
        "{}",
        told.error
    );
}

#[test]
fn a_client_keeps_its_server_alive_until_the_server_is_stopped() {
    let sandbox = Sandbox::new("keepalive");
    sandbox.ok(&["build"]);
    let server = sandbox.started(&["start", "server", "--idle", "2s"]);
    let client = sandbox.started(&["start", "client", "--server", &server]);
    assert_eq!(sandbox.listed(&client)["server"], server.as_str());
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(
        sandbox.listed(&server)["alive"],
        true,
        "the client held the lease of its server"
    );

    let stopped = sandbox.ok(&["stop", &server]);
    assert_eq!(stopped[0]["ended"]["reason"], "stopped");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        sandbox.listed(&server)["alive"],
        false,
        "the client revived the lease of a stopped server"
    );
    assert_eq!(sandbox.listed(&client)["alive"], true);
    sandbox.ok(&["stop", &client]);
}

#[test]
fn a_request_that_waits_keeps_its_client_alive_past_the_idle_time() {
    let sandbox = Sandbox::new("held");
    sandbox.ok(&["build", "client"]);
    let client = sandbox.started(&["start", "client", "--idle", "2s"]);
    let socket = sandbox
        .root
        .join(format!("target/runs/{client}/control.sock"));
    let listener = UnixListener::bind(socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let answered = std::thread::scope(|scope| {
        let waited =
            scope.spawn(|| sandbox.run_in("", &["wait", &client, "joined", "--timeout", "20"]));
        let start = Instant::now();
        let mut peer = loop {
            if let Ok((peer, _)) = listener.accept() {
                break peer;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the wait connected to the control socket"
            );
            std::thread::sleep(Duration::from_millis(50));
        };
        std::thread::sleep(Duration::from_secs(4));
        peer.write_all(b"\"done\"\n").unwrap();
        waited.join().unwrap()
    });
    assert_eq!(
        String::from_utf8_lossy(&answered.stdout).trim(),
        "\"done\"",
        "{}",
        String::from_utf8_lossy(&answered.stderr)
    );
    assert_eq!(
        sandbox.listed(&client)["alive"],
        true,
        "the client was stopped as idle under a request that waited"
    );
    sandbox.ok(&["stop", &client]);
}

#[test]
fn a_name_is_refused_while_the_game_of_a_killed_guard_still_runs() {
    let sandbox = Sandbox::new("orphan");
    sandbox.ok(&["build", "server"]);
    let started = sandbox.ok(&["start", "server", "--name", "orphan", "--wait"]);
    let game = started["pid"].to_string();
    kill(&parent(&game));
    let start = Instant::now();
    while sandbox.listed("orphan")["alive"] == true {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the lock of a killed guard is free"
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    let told =
        format!("still runs as pid {game}: kill {game}, then start it under the name orphan again");
    for refused in [
        &["start", "server", "--name", "orphan"][..],
        &["cmd", "orphan", "list"],
        &["stop", "orphan"],
    ] {
        let error = sandbox.fail(refused).error;
        assert!(error.contains(&told), "{refused:?}: {error}");
    }
    assert!(alive(&started["pid"]), "nothing killed the game by its pid");

    kill(&game);
    while alive(&started["pid"]) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the killed game is gone"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let gone = sandbox.fail(&["cmd", "orphan", "list"]).error;
    assert!(gone.contains(&format!("pid {game}, is gone")), "{gone}");
    let again = sandbox.ok(&["start", "server", "--name", "orphan"]);
    assert_eq!(again["state"], "reused");
    sandbox.ok(&["stop", "orphan"]);
}

#[test]
fn a_game_that_ignores_term_ends_killed_after_a_stop_and_after_an_idle_stop() {
    let sandbox = Sandbox::new("stubborn");
    sandbox.ok(&["build", "server"]);
    let stubborn = ["start", "server", "--wait", "--env", "FAKE_STUBBORN=1"];
    let idle = sandbox.started(&[&stubborn[..], &["--idle", "1s"]].concat());
    let asked = sandbox.started(&stubborn);
    let stopped = sandbox.ok(&["stop", &asked]);
    assert_eq!(stopped[0]["ended"]["reason"], "killed");
    assert_eq!(stopped[0]["ended"]["status"], 137);
    let ended = sandbox.ended_within(&idle, Duration::from_secs(5));
    assert_eq!(ended["reason"], "killed");
    let told = sandbox.fail(&["cmd", &asked, "list"]).error;
    assert!(told.contains("was killed at"), "{told}");
}
