//! The backend as a whole: what `hello` offers, and what it refuses.
use std::path::PathBuf;

use losos_installer::serve;

use crate::scratch::Scratch;

#[test]
fn an_install_is_refused_for_a_disk_not_offered() {
    let config = serve::Config {
        name: "LosOS Desktop".into(),
        repart_definitions: PathBuf::from("/nonexistent"),
        sysupdate_templates: PathBuf::from("/nonexistent"),
        esp: PathBuf::from("/nonexistent"),
        medium: "/nonexistent".into(),
        work: PathBuf::from("/nonexistent"),
        source: None,
        index: None,
        local_source: None,
        bios_boot: None,
        release_repo: None,
        release_version: None,
        release_channel: None,
        report_repo: None,
        report_client_id: None,
        report_login: None,
        report_api: None,
        encryption: None,
    };
    let input = "{\"method\":\"install\",\"disk\":\"/dev/not-a-disk\"}\nbogus\n";
    let (tx, rx) = std::sync::mpsc::channel();
    struct Sink(std::sync::mpsc::Sender<u8>);
    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            buf.iter().for_each(|b| {
                let _ = self.0.send(*b);
            });
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serve::run(&config, input.as_bytes(), Sink(tx));
    let out = String::from_utf8(rx.iter().collect()).unwrap();
    let events: Vec<serde_json::Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(events[0]["event"], "hello");
    assert_eq!(events[0]["name"], "LosOS Desktop");
    assert_eq!(events[1]["event"], "failed");
    assert!(
        events[1]["message"]
            .as_str()
            .unwrap()
            .contains("/dev/not-a-disk")
    );
    assert_eq!(events[2]["event"], "failed");
    assert_eq!(events.len(), 3);
}

#[test]
fn hello_names_a_release_disk_only_when_it_holds_a_release() {
    let dir = Scratch::new("hello");
    let mut config = serve::Config {
        name: "LosOS Desktop".into(),
        repart_definitions: PathBuf::from("/nonexistent"),
        sysupdate_templates: PathBuf::from("/nonexistent"),
        esp: PathBuf::from("/nonexistent"),
        medium: "/nonexistent".into(),
        work: PathBuf::from("/nonexistent"),
        source: Some("https://proxy.example/".into()),
        index: Some("https://index.example/".into()),
        local_source: Some(dir.0.join("release")),
        bios_boot: None,
        release_repo: None,
        release_version: None,
        release_channel: None,
        report_repo: None,
        report_client_id: None,
        report_login: None,
        report_api: None,
        encryption: None,
    };
    assert!(serve::hello(&config).get("release").is_none());
    dir.write("release/SHA256SUMS", "");
    assert_eq!(
        serve::hello(&config)["release"],
        dir.0.join("release").to_string_lossy().as_ref()
    );
    config.local_source = None;
    assert_eq!(serve::hello(&config)["source"], "https://index.example/");
}

fn quiet_config() -> serve::Config {
    serve::Config {
        name: "LosOS Desktop".into(),
        repart_definitions: PathBuf::from("/nonexistent"),
        sysupdate_templates: PathBuf::from("/nonexistent"),
        esp: PathBuf::from("/nonexistent"),
        medium: "/nonexistent".into(),
        work: PathBuf::from("/nonexistent"),
        source: None,
        index: None,
        local_source: None,
        bios_boot: None,
        release_repo: Some("losos-project/desktop".into()),
        release_version: Some("20261027.081500".into()),
        release_channel: None,
        report_repo: None,
        report_client_id: None,
        report_login: None,
        report_api: None,
        encryption: None,
    }
}

#[test]
fn reports_are_offered_only_with_an_app_to_sign_in_with() {
    let mut config = quiet_config();
    assert!(serve::hello(&config).get("report").is_none());
    config.report_client_id = Some("Iv23liExample".into());
    assert_eq!(serve::hello(&config)["report"], "losos-project/desktop");
    config.report_repo = Some("someone/fork".into());
    assert_eq!(serve::hello(&config)["report"], "someone/fork");
    let target = serve::report_target(&config).unwrap();
    assert_eq!(target.login, "https://github.com");
    assert_eq!(target.api, "https://api.github.com");
}

#[test]
fn nothing_is_reported_before_an_install_fails() {
    let mut config = quiet_config();
    config.report_client_id = Some("Iv23liExample".into());
    let input = "{\"method\":\"report\"}\n{\"method\":\"report_send\"}\n";
    let out = SharedSink::default();
    serve::run(&config, input.as_bytes(), out.clone());
    let events: Vec<serde_json::Value> = String::from_utf8(out.0.lock().unwrap().clone())
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(events[1]["event"], "report_failed");
    assert_eq!(events[2]["event"], "report_failed");
    assert_eq!(events.len(), 3);
}

/// A writer `serve::run` can own, read through a clone once it returns.
#[derive(Clone, Default)]
struct SharedSink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for SharedSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
