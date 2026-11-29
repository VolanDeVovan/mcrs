use std::time::Duration;

use serde_json::json;

use crate::support::Sandbox;
use crate::support::alive;

#[test]
fn a_server_starts_answers_its_console_and_stops_with_a_record() {
    let sandbox = Sandbox::new("lifecycle");
    sandbox.ok(&["build", "server"]);
    let started = sandbox.ok(&["start", "server", "--name", "main"]);
    assert_eq!(started["id"], "main");
    assert_eq!(started["log"], "target/runs/main/log.txt");
    assert_eq!(started["state"], "new");

    let ready = sandbox.ok(&["wait", "main", "ready", "--timeout", "10"]);
    let port = &started["port"];
    assert_eq!(
        ready["line"],
        format!("entering Playing state on port {port}")
    );

    let answered = sandbox.ok(&["cmd", "main", "say hi", "list"]);
    assert_eq!(answered[0]["reply"], json!(["answer to say hi"]));
    assert_eq!(answered[1]["reply"], json!(["answer to list"]));
    let log = std::fs::read_to_string(sandbox.root.join("target/runs/main/log.txt")).unwrap();
    let marked: Vec<&str> = log.lines().collect();
    let line = usize::try_from(answered[1]["line"].as_u64().unwrap()).unwrap();
    assert_eq!(marked[line - 1], "playtest> list");
    assert_eq!(marked[line], "INFO mcrs_console: answer to list");

    let taken = sandbox.fail(&["start", "server", "--name", "main"]);
    assert_eq!(taken.code, Some(1));
    assert!(taken.error.contains("live run"), "{}", taken.error);

    let unknown = sandbox.fail(&["wait", "main", "world_ready"]);
    assert_eq!(unknown.code, Some(1));
    assert!(
        unknown.error.contains("joined, world_ready or on_ground"),
        "{}",
        unknown.error
    );

    let stopped = sandbox.ok(&["stop", "main"]);
    assert_eq!(stopped[0]["ended"]["reason"], "stopped");
    assert!(!alive(&started["pid"]), "the game outlived stop");
    let gone = sandbox.fail(&["cmd", "main", "list"]);
    assert!(gone.error.contains("main was stopped at"), "{}", gone.error);
}

#[test]
fn two_starts_at_once_get_two_ids_and_a_game_that_dies_keeps_its_status() {
    let sandbox = Sandbox::new("ids");
    sandbox.ok(&["build", "server"]);
    let ids: Vec<String> = std::thread::scope(|scope| {
        let starts: Vec<_> = (0..2)
            .map(|_| scope.spawn(|| sandbox.started(&["start", "server", "--env", "FAKE_EXIT=7"])))
            .collect();
        starts
            .into_iter()
            .map(|start| start.join().unwrap())
            .collect()
    });
    assert_ne!(ids[0], ids[1]);
    for id in &ids {
        let ended = sandbox.ended_within(id, Duration::from_secs(5));
        assert_eq!(ended["reason"], "exited");
        assert_eq!(ended["status"], 7);
    }
    let dead = sandbox.fail(&["wait", &ids[0], "ready"]);
    assert!(
        dead.error.contains("exited with status 7"),
        "{}",
        dead.error
    );
}

#[test]
fn a_call_outside_the_root_of_the_worktree_is_a_usage_error() {
    let sandbox = Sandbox::new("root");
    let output = sandbox.run_in("docs", &["list"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn console_calls_at_once_each_get_only_their_own_reply() {
    let sandbox = Sandbox::new("turns");
    sandbox.ok(&["build", "server"]);
    let id = sandbox.started(&["start", "server", "--wait"]);
    let (sandbox, id) = (&sandbox, &id);
    let answered: Vec<_> = std::thread::scope(|scope| {
        let calls: Vec<_> = ["say a", "say b", "say c"]
            .into_iter()
            .map(|command| scope.spawn(move || (command, sandbox.ok(&["cmd", id, command]))))
            .collect();
        calls.into_iter().map(|call| call.join().unwrap()).collect()
    });
    for (command, reply) in answered {
        assert_eq!(
            reply,
            json!([{"command": command, "line": reply[0]["line"], "reply": [format!("answer to {command}")]}])
        );
    }
    sandbox.ok(&["stop", id]);
}

#[test]
fn stop_takes_a_prefix_and_stops_the_known_ids_before_it_names_the_unknown() {
    let sandbox = Sandbox::new("prefix");
    sandbox.ok(&["build", "server"]);
    for name in ["p-a", "p-b", "other"] {
        sandbox.ok(&["start", "server", "--name", name]);
    }
    sandbox.ok(&["stop", "p-b"]);

    let mixed = sandbox.run_in("", &["stop", "other", "nope", "none"]);
    assert_eq!(mixed.status.code(), Some(1));
    let error = String::from_utf8_lossy(&mixed.stderr);
    assert!(error.contains("no run nope, none;"), "{error}");
    let stopped: serde_json::Value = serde_json::from_slice(&mixed.stdout).unwrap();
    assert_eq!(stopped[0]["id"], "other");
    assert_eq!(sandbox.listed("other")["alive"], false);
    assert_eq!(sandbox.listed("p-a")["alive"], true);

    let listed = sandbox.ok(&["list", "--prefix", "p-"]);
    let ids: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|run| run["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["p-a", "p-b"],
        "a prefix lists its runs, alive and finished"
    );

    let stopped = sandbox.ok(&["stop", "--prefix", "p-"]);
    let ids: Vec<&str> = stopped
        .as_array()
        .unwrap()
        .iter()
        .map(|run| run["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["p-a"], "a prefix takes the live runs only");
    assert_eq!(sandbox.listed("p-a")["alive"], false);
}

#[test]
fn a_wrong_command_line_is_a_usage_error() {
    let sandbox = Sandbox::new("usage");
    let cases: [&[&str]; 4] = [
        &["start", "client", "--offscreen", "0x720"],
        &["start", "client", "--offscreen", "1280x0"],
        &["start", "client", "--offscreen", "1280"],
        &["stop"],
    ];
    for case in cases {
        assert_eq!(sandbox.fail(case).code, Some(2), "{case:?}");
    }
}
