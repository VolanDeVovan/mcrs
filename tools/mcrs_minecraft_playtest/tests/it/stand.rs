use std::time::Duration;

use crate::support::Sandbox;

#[test]
fn a_named_run_started_again_keeps_its_game_folder_and_starts_a_new_log() {
    let sandbox = Sandbox::new("stand");
    sandbox.ok(&["build", "server"]);
    let first = sandbox.ok(&["start", "server", "--name", "stand", "--seed", "1"]);
    assert_eq!(first["state"], "new");
    assert!(first["previous"].is_null(), "{first}");
    sandbox.ok(&["wait", "stand", "ready", "--timeout", "10"]);
    sandbox.ok(&["cmd", "stand", "say first"]);
    let run = sandbox.root.join("target/runs/stand");
    std::fs::write(run.join("game/world.dat"), "blocks").unwrap();
    sandbox.ok(&["stop", "stand"]);

    let same = sandbox.ok(&["start", "server", "--name", "stand", "--seed", "1"]);
    assert_eq!(same["state"], "reused");
    assert!(same["note"].is_null(), "{same}");
    sandbox.ok(&["stop", "stand"]);
    let before = sandbox.listed("stand")["started"].clone();
    assert!(before.is_string(), "{before}");

    let second = sandbox.ok(&[
        "start", "server", "--name", "stand", "--seed", "7", "--wait",
    ]);
    assert_eq!(second["state"], "reused");
    assert_eq!(second["previous"]["seed"], "1");
    assert_eq!(second["previous"]["ended"]["reason"], "stopped");
    assert_eq!(second["previous"]["started"], before);
    assert!(second["note"].is_string(), "{second}");
    assert_eq!(
        std::fs::read_to_string(run.join("game/world.dat")).unwrap(),
        "blocks"
    );
    let log = std::fs::read_to_string(run.join("log.txt")).unwrap();
    assert!(!log.contains("say first"), "{log}");
    assert!(log.contains("entering Playing state"), "{log}");
    sandbox.ok(&["stop", "stand"]);
}

#[test]
fn start_with_wait_returns_after_the_server_is_ready() {
    let sandbox = Sandbox::new("wait");
    sandbox.ok(&["build", "server"]);
    let started = sandbox.ok(&["start", "server", "--wait", "--env", "FAKE_DELAY=1"]);
    let log = std::fs::read_to_string(sandbox.root.join(started["log"].as_str().unwrap())).unwrap();
    assert!(log.contains("entering Playing state"), "{log:?}");
    sandbox.ok(&["stop", started["id"].as_str().unwrap()]);
}

#[test]
fn two_starts_with_one_new_name_leave_the_run_of_the_winner_alive() {
    let sandbox = Sandbox::new("twins");
    sandbox.ok(&["build", "server"]);
    for round in 0..4 {
        let name = format!("twin-{round}");
        let started = std::thread::scope(|scope| {
            let starts: Vec<_> = (0..2)
                .map(|_| scope.spawn(|| sandbox.run_in("", &["start", "server", "--name", &name])))
                .collect();
            starts
                .into_iter()
                .map(|start| start.join().unwrap())
                .filter(|output| output.status.success())
                .count()
        });
        assert_eq!(started, 1, "one start of {name} wins");
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(
            sandbox.listed(&name)["alive"],
            true,
            "the start that lost removed the folder of {name}"
        );
        sandbox.ok(&["stop", &name]);
    }
}
