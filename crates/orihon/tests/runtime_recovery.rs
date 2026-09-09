use std::fs;
use std::process::{Command, Stdio};
use std::time::Duration;

use orihon::artifact::{
    create_artifact, init_project, ArtifactArchetype, ArtifactId, SourceRevision,
};
use orihon::server::{create_descriptor, descriptor_path, RuntimeDescriptor};
use tempfile::TempDir;
use uuid::Uuid;

#[test]
fn open_recovers_from_a_malformed_descriptor() {
    let fixture = Fixture::new();
    let path = fixture.descriptor();
    fs::create_dir_all(path.parent().expect("runtime parent")).expect("runtime");
    fs::write(&path, "{broken").expect("stale descriptor");

    let opened = fixture.run(&["open", "recovery-test", "--no-browser"]);

    fixture.assert_success(&opened);
    fixture.stop();
}

#[test]
fn open_recovers_from_an_unreachable_descriptor_instance() {
    let fixture = Fixture::new();
    let descriptor = RuntimeDescriptor {
        artifact_id: fixture.id.clone(),
        pid: u32::MAX,
        port: 9,
        instance_id: Uuid::now_v7(),
        source_revision: SourceRevision::from_bytes(b"stale"),
    };
    create_descriptor(&fixture.descriptor(), &descriptor).expect("stale descriptor");

    let opened = fixture.run(&["open", "recovery-test", "--no-browser"]);

    fixture.assert_success(&opened);
    fixture.stop();
}

#[test]
fn open_recovers_after_the_previous_server_crashes() {
    let fixture = Fixture::new();
    let mut server = Command::new(env!("CARGO_BIN_EXE_orihon"))
        .arg("--repo")
        .arg(fixture.project.path())
        .args(["serve", "recovery-test"])
        .env("ORIHON_RUNTIME_DIR", fixture.runtime.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("server process");
    for _ in 0..50 {
        if fixture.descriptor().exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(fixture.descriptor().exists());
    server.kill().expect("crash server");
    server.wait().expect("collect crashed server");

    let reopened = fixture.run(&["open", "recovery-test", "--no-browser"]);

    fixture.assert_success(&reopened);
    fixture.stop();
}

struct Fixture {
    project: TempDir,
    runtime: TempDir,
    id: ArtifactId,
}

impl Fixture {
    fn new() -> Self {
        let project = TempDir::new().expect("project");
        let runtime = TempDir::new().expect("runtime");
        init_project(project.path()).expect("init");
        let id = ArtifactId::parse("recovery-test").expect("id");
        create_artifact(
            project.path(),
            &id,
            ArtifactArchetype::Proposal,
            "Recovery test",
        )
        .expect("artifact");
        Self {
            project,
            runtime,
            id,
        }
    }

    fn descriptor(&self) -> std::path::PathBuf {
        descriptor_path(self.runtime.path(), self.project.path(), &self.id)
            .expect("descriptor path")
    }

    fn run(&self, arguments: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_orihon"))
            .arg("--repo")
            .arg(self.project.path())
            .args(arguments)
            .env("ORIHON_RUNTIME_DIR", self.runtime.path())
            .output()
            .expect("run orihon")
    }

    fn assert_success(&self, output: &std::process::Output) {
        assert!(
            output.status.success(),
            "stdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn stop(&self) {
        self.assert_success(&self.run(&["stop", "recovery-test"]));
    }
}
