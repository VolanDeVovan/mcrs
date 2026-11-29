use crate::support::Sandbox;
use crate::support::touch;

#[test]
fn start_refuses_a_binary_whose_sources_changed_after_the_start_of_its_build() {
    let sandbox = Sandbox::new("freshness");
    let unbuilt = sandbox.fail(&["start", "server"]);
    assert!(unbuilt.error.contains("unstamped"), "{}", unbuilt.error);
    assert!(
        unbuilt.error.contains("cargo playtest build server"),
        "{}",
        unbuilt.error
    );

    sandbox.ok(&["build", "server"]);
    let binary = sandbox.root.join("target/release/mcrs");
    let built = std::fs::metadata(&binary).unwrap().modified().unwrap();
    touch(&sandbox.root.join("notes.md"));
    std::fs::write(sandbox.root.join("docs/Cargo.toml"), "[package]\n").unwrap();
    let id = sandbox.started(&["start", "server"]);
    sandbox.ok(&["stop", &id]);

    touch(&sandbox.root.join("game.rs"));
    touch(&sandbox.root.join("with space.rs"));
    touch(&sandbox.root.join("Cargo.toml"));
    let stale = sandbox.fail(&["start", "server"]);
    assert!(
        stale.error.contains("stale: 3 of its sources")
            && stale.error.contains("(Cargo.toml, game.rs, with space.rs)")
            && stale.error.contains("cargo playtest build server"),
        "{}",
        stale.error
    );

    sandbox.ok(&["build", "server"]);
    assert_eq!(
        std::fs::metadata(&binary).unwrap().modified().unwrap(),
        built,
        "the second build left the binary as it was"
    );
    let id = sandbox.started(&["start", "server"]);
    sandbox.ok(&["stop", &id]);

    std::fs::remove_file(sandbox.root.join("game.rs")).unwrap();
    let missing = sandbox.fail(&["start", "server"]);
    assert!(
        missing.error.contains("stale: 1 of its sources") && missing.error.contains("(game.rs)"),
        "{}",
        missing.error
    );
}
