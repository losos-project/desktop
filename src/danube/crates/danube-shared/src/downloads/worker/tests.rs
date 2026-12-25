use super::*;

/// A download cancelled before its Start arrives never reaches aria2: its
/// empty file goes, and WebKit's thread hears that it was cancelled.
#[test]
fn a_download_cancelled_early_never_starts() {
    let path = std::env::temp_dir().join(format!("danube-worker-{}", std::process::id()));
    std::fs::write(&path, b"").unwrap();
    let (commands, heard) = Commands::channel(|| {});
    let (ask, requests) = crossbeam_channel::unbounded();
    ask.send(Request::Cancel(7)).unwrap();
    let job = Job {
        id: 7,
        uri: "https://example.org/file".into(),
        path: path.clone(),
        cookie: None,
        referer: None,
        user_agent: "Danube".into(),
    };
    ask.send(Request::Start(job)).unwrap();
    drop(ask);
    run(requests, &commands, (1, 1));
    assert!(!path.exists());
    let update = heard.try_recv().unwrap();
    assert!(matches!(
        update,
        EngineCommand::Download(DownloadCommand::Update(Update::Cancelled(7)))
    ));
    assert!(heard.try_recv().is_err());
}
