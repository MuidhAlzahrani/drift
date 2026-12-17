use super::*;

pub(super) fn check_downloads(app: &mut App) {
    let playing = track("playing0001", "Playing");
    let selected = track("selected001", "Selected");
    let buffered = track("buffered001", "Buffered");
    app.keymap = Keymap::default();
    app.pending.clear();
    app.mode = Mode::Normal;
    app.view = View::Results;
    app.on_radio = false;
    app.queue = vec![playing.clone()];
    app.current = Some(0);
    app.results = vec![selected.clone()];
    app.buffered = vec![buffered.clone()];
    app.set_selected(0);
    assert_eq!(
        app.download_tracks(DownloadTarget::Current)
            .unwrap()
            .as_slice(),
        std::slice::from_ref(&playing)
    );
    assert_eq!(
        app.download_tracks(DownloadTarget::Selected)
            .unwrap()
            .as_slice(),
        std::slice::from_ref(&selected)
    );
    assert_eq!(
        app.download_tracks(DownloadTarget::All).unwrap(),
        [selected.clone(), buffered]
    );

    app.view = View::Queue;
    assert_eq!(
        app.download_tracks(DownloadTarget::All).unwrap().as_slice(),
        std::slice::from_ref(&playing)
    );
    app.store.playlists.clear();
    app.store
        .playlists
        .insert("Downloads".into(), vec![selected.clone()]);
    app.view = View::Playlists;
    app.open = None;
    app.set_selected(0);
    assert!(app.download_tracks(DownloadTarget::Selected).is_err());
    assert_eq!(
        app.download_tracks(DownloadTarget::All).unwrap().as_slice(),
        std::slice::from_ref(&selected)
    );
    app.open_menu();
    assert!(app
        .menu_items
        .iter()
        .any(|item| item.action == MenuAction::DownloadAll));
    app.close_menu();
    app.open_selected_playlist();
    assert_eq!(
        app.download_tracks(DownloadTarget::Selected)
            .unwrap()
            .as_slice(),
        std::slice::from_ref(&selected)
    );
    assert_eq!(
        app.download_tracks(DownloadTarget::All).unwrap(),
        [selected]
    );
    app.open_menu();
    assert!(app
        .menu_items
        .iter()
        .any(|item| item.action == MenuAction::Download));
    app.close_menu();

    app.audio.download_dir.clear();
    for mode in [
        Mode::Normal,
        Mode::Lyrics,
        Mode::LyricsArtwork,
        Mode::LyricsStage,
        Mode::LyricsCard,
    ] {
        app.mode = mode;
        app.status = None;
        press(app, KeyCode::Char('D'));
        assert!(app
            .status
            .as_ref()
            .is_some_and(|status| status.level == Level::Error));
        assert!(app.download_status.is_none());
    }
    app.mode = Mode::Normal;
    app.audio = Audio::default();
    app.download_status = Some("Downloading 1/2".into());
    app.start_download(|| panic!("must not start overlapping batches"));
    assert!(app
        .status
        .as_ref()
        .unwrap()
        .text
        .contains("already running"));

    app.busy = Some("Searching".into());
    app.on_event(AppEvent::DownloadProgress {
        completed: 1,
        total: 2,
    });
    assert_eq!(app.download_status.as_deref(), Some("Downloading 2/2"));
    app.on_event(AppEvent::DownloadFinished {
        directory: "downloads".into(),
        result: Ok(download::Summary {
            saved: 1,
            failed: 1,
            first_error: Some("unavailable".into()),
        }),
    });
    assert!(app.download_status.is_none());
    assert_eq!(app.busy.as_deref(), Some("Searching"));
    assert!(app.status.as_ref().unwrap().text.contains("failed 1"));
    assert_eq!(app.queue, [playing]);
    assert_eq!(app.current, Some(0));

    let (tx, rx) = mpsc::channel();
    let old_tx = std::mem::replace(&mut app.tx, tx);
    app.start_download(|| Err("offline".into()));
    assert!(app.download_status.is_some());
    app.on_event(rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap());
    assert!(app.download_status.is_none());
    assert_eq!(
        app.status.as_ref().unwrap().text,
        "Download failed: offline"
    );
    app.tx = old_tx;
    app.current = None;
    assert!(app.download_tracks(DownloadTarget::Current).is_err());
    app.view = View::Results;
    app.results.clear();
    app.buffered.clear();
    assert!(app.download_tracks(DownloadTarget::All).is_err());
}
