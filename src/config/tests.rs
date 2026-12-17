use super::*;

#[test]
fn default_file_parses_back() {
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &Ui::default(),
        &Discord::default(),
        &Lastfm::default(),
            &Listenbrainz::default(),
        &Audio::default(),
    );
    let c: Config = toml::from_str(&text).unwrap();
    let d = Playback::default();
    assert_eq!(c.playback.volume, d.volume);
    assert_eq!(c.playback.repeat, d.repeat);
    assert_eq!(c.playback.seek_step, 5.0);
    assert!(c.playback.restore_session);
    assert!(!c.artist.popular_first);
}

#[test]
fn default_file_has_the_crossfade_defaults() {
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &Ui::default(),
        &Discord::default(),
        &Lastfm::default(),
        &Listenbrainz::default(),
        &Audio::default(),
    );
    let c: Config = toml::from_str(&text).unwrap();
    let d = Crossfade::default();
    assert_eq!(
        (
            c.crossfade.enabled,
            c.crossfade.duration,
            c.crossfade.skip_duration,
            c.crossfade.start_fade,
            c.crossfade.min_track,
            c.crossfade.gapless_albums,
            c.crossfade.curve,
        ),
        (
            d.enabled,
            d.duration,
            d.skip_duration,
            d.start_fade,
            d.min_track,
            d.gapless_albums,
            d.curve,
        )
    );
    assert_eq!((c.crossfade.fade_in_curve, c.crossfade.fade_out_curve), (None, None));
}

#[test]
fn crossfade_section() {
    let c: Config = toml::from_str("").unwrap();
    assert!(!c.crossfade.enabled);
    assert_eq!(c.crossfade.in_curve(), FadeCurve::EqualPower);
    let c: Config = toml::from_str(
        "[crossfade]\nenabled = true\nduration = 8\ncurve = \"linear\"\nfade_out_curve = \"s-curve\"",
    )
    .unwrap();
    assert!(c.crossfade.enabled);
    assert_eq!(c.crossfade.duration, 8.0);
    assert_eq!(c.crossfade.in_curve(), FadeCurve::Linear);
    assert_eq!(c.crossfade.out_curve(), FadeCurve::SCurve);
    assert!(toml::from_str::<Config>("[crossfade]\ncurve = \"bouncy\"").is_err());
}

#[test]
fn crossfade_sanitize() {
    assert!(Crossfade::default().sanitize().is_none());
    let mut c = Crossfade {
        duration: -1.0,
        skip_duration: f64::NAN,
        start_fade: 99.0,
        min_track: 5.0,
        ..Crossfade::default()
    };
    let warning = c.sanitize().expect("bad values are reported");
    assert_eq!(
        (c.duration, c.skip_duration, c.start_fade, c.min_track),
        (6.0, 2.0, 0.0, 5.0)
    );
    assert!(warning.starts_with("config.toml [crossfade]: "));
    assert!(warning.contains("duration") && warning.contains("start_fade"));
}

#[test]
fn loading_a_missing_file_does_not_create_it() {
    let dir = std::env::temp_dir().join(format!("drift-config-missing-{}", std::process::id()));
    let path = dir.join("config.toml");
    let _ = fs::remove_dir_all(&dir);

    let (_, warning) = Config::load_from(&path);

    assert!(warning.is_none());
    assert!(
        !path.exists(),
        "first-run setup relies on the file being absent"
    );
}

#[test]
fn artist_section() {
    let c: Config = toml::from_str("[artist]\npopular_first = true").unwrap();
    assert!(c.artist.popular_first);
    let c: Config = toml::from_str("[playback]\nvolume = 10").unwrap();
    assert!(!c.artist.popular_first);
}

#[test]
fn partial_and_empty_files() {
    let c: Config = toml::from_str("").unwrap();
    assert_eq!(c.playback.volume, 80);
    let c: Config =
        toml::from_str("[playback]\nvolume = 10\nrepeat = \"one\"\nseek_step = 10").unwrap();
    assert_eq!(
        (c.playback.volume, c.playback.repeat),
        (10, RepeatMode::One)
    );
    assert_eq!(c.playback.seek_step, 10.0);
    assert!(toml::from_str::<Config>("[playback]\nrepeat = \"sometimes\"").is_err());
}

#[test]
fn sanitize_bad_values() {
    let mut p = Playback {
        volume: 250,
        seek_step: -3.0,
        volume_step: 900.0,
        ..Playback::default()
    };
    p.sanitize();
    assert_eq!((p.volume, p.seek_step, p.volume_step), (100, 5.0, 100.0));
}

#[test]
fn accent_color_parsing() {
    // Default is cyan
    let c: Config = toml::from_str("").unwrap();
    assert_eq!(c.ui.accent, Color::Cyan);

    // Named colors
    let c: Config = toml::from_str("[ui]\naccent = \"red\"").unwrap();
    assert_eq!(c.ui.accent, Color::Red);
    let c: Config = toml::from_str("[ui]\naccent = \"green\"").unwrap();
    assert_eq!(c.ui.accent, Color::Green);
    let c: Config = toml::from_str("[ui]\naccent = \"magenta\"").unwrap();
    assert_eq!(c.ui.accent, Color::Magenta);

    // Hex value
    let c: Config = toml::from_str("[ui]\naccent = \"#FF8800\"").unwrap();
    assert_eq!(c.ui.accent, Color::Rgb(255, 136, 0));

    // Invalid color is an error
    assert!(toml::from_str::<Config>("[ui]\naccent = \"notacolor\"").is_err());

    // Roundtrip: render then parse
    let u = Ui {
        accent: Color::Blue,
        ..Ui::default()
    };
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &u,
        &Discord::default(),
        &Lastfm::default(),
            &Listenbrainz::default(),
        &Audio::default(),
    );
    let c: Config = toml::from_str(&text).unwrap();
    assert_eq!(c.ui.accent, Color::Blue);
}

#[test]
fn layout_setting() {
    let c: Config = toml::from_str("").unwrap();
    assert_eq!(c.ui.layout, 1);
    let c: Config = toml::from_str("[ui]\nlayout = 3").unwrap();
    assert_eq!(c.ui.layout, 3);
    let c: Config = toml::from_str("[ui]\nlayout = 2").unwrap();
    assert_eq!(c.ui.layout, 2);

    let c: Config = toml::from_str(
        "[ui]\nborder = \"rounded\"\nlist_width = 60\nlyrics_width = 30\nside_panel = false\nvisualizer = false\nstatus_bar = false",
    )
    .unwrap();
    assert_eq!(c.ui.border, Border::Rounded);
    assert_eq!((c.ui.list_width, c.ui.lyrics_width), (60, 30));
    assert!(!c.ui.side_panel && !c.ui.visualizer && !c.ui.status_bar);
    assert!(toml::from_str::<Config>("[ui]\nborder = \"wavy\"").is_err());

    let mut ui = Ui {
        list_width: 10,
        lyrics_width: 90,
        ..Ui::default()
    };
    let warning = ui.sanitize().unwrap();
    assert!(warning.contains("list_width") && warning.contains("lyrics_width"));
    assert_eq!((ui.list_width, ui.lyrics_width), (70, 40));

    let mut ui = Ui {
        layout: 7,
        ..Ui::default()
    };
    assert!(ui.sanitize().is_some());
    assert_eq!(ui.layout, 1);
    assert!(ui.sanitize().is_none());

    let ui = Ui {
        layout: 2,
        ..Ui::default()
    };
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &ui,
        &Discord::default(),
        &Lastfm::default(),
            &Listenbrainz::default(),
        &Audio::default(),
    );
    let c: Config = toml::from_str(&text).unwrap();
    assert_eq!(c.ui.layout, 2);
}

#[test]
fn keys_section() {
    let c: Config = toml::from_str("").unwrap();
    assert!(c.keys.is_empty());
    let c: Config =
        toml::from_str("[keys]\nquit = \"Q\"\nmove_down = [\"e\", \"down\"]").unwrap();
    assert!(Keymap::build(&c.keys).is_ok());
    assert_eq!(c.keys.len(), 2);

    let c: Config = toml::from_str("[keys]\ntoggle_queue_sidebar = \"ctrl+q\"").unwrap();
    assert!(Keymap::build(&c.keys).is_ok());
    assert!(c.keys.contains_key("toggle_queue_sidebar"));
}

#[test]
fn lastfm_section() {
    let c: Config = toml::from_str("").unwrap();
    assert_eq!(c.lastfm.credentials(), None);
    let c: Config = toml::from_str("[lastfm]\napi_key = \"key\"").unwrap();
    assert_eq!(c.lastfm.credentials(), None, "the secret is required too");
    let c: Config =
        toml::from_str("[lastfm]\napi_key = \" key \"\napi_secret = \" secret \"").unwrap();
    assert_eq!(c.lastfm.credentials(), Some(("key", "secret")));
}

#[test]
fn listenbrainz_section() {
    let c: Config = toml::from_str("").unwrap();
    assert_eq!(c.listenbrainz.token(), None);
    let c: Config = toml::from_str("[listenbrainz]\ntoken = \"  \"").unwrap();
    assert_eq!(c.listenbrainz.token(), None, "a blank token means off");
    let c: Config = toml::from_str("[listenbrainz]\ntoken = \" abc \"").unwrap();
    assert_eq!(c.listenbrainz.token(), Some("abc"));
}

#[test]
fn lastfm_roundtrip() {
    let l = Lastfm {
        api_key: "abc123".into(),
        api_secret: "se\"cr\\et".into(),
    };
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &Ui::default(),
        &Discord::default(),
        &l,
        &Listenbrainz::default(),
        &Audio::default(),
    );
    let c: Config = toml::from_str(&text).unwrap();
    assert_eq!(c.lastfm.api_key, "abc123");
    assert_eq!(c.lastfm.api_secret, "se\"cr\\et");
}

#[test]
fn audio_section() {
    let c: Config = toml::from_str("").unwrap();
    assert!(!c.audio.download);
    assert_eq!(c.audio.cookies(), None);
    assert_eq!(c.audio.stream_client(), None);
    let c: Config = toml::from_str(
        "[audio]\ndownload = true\ndownload_max_minutes = 10\ncookies_from_browser = \" firefox \"\nstream_client = \" android_vr \"",
    )
    .unwrap();
    assert_eq!(c.audio.cookies(), Some("firefox"));
    assert_eq!(c.audio.stream_client(), Some("android_vr"));
    assert!(c.audio.should_download(Some(600)));
    assert!(!c.audio.should_download(Some(601)));
    assert!(!c.audio.should_download(None));
    let mut a = c.audio.clone();
    a.download_max_minutes = 0;
    assert!(a.should_download(Some(10_000)));
    a.download = false;
    assert!(!a.should_download(Some(1)));
}

#[test]
fn download_directory_paths() {
    let mut audio = Audio::default();
    assert_eq!(audio.download_dir, "~/Music/drift");
    let home = dirs::home_dir().unwrap();
    assert_eq!(
        audio.download_directory().unwrap(),
        home.join("Music/drift")
    );
    audio.download_dir = "~".into();
    assert_eq!(audio.download_directory().unwrap(), home);
    audio.download_dir = "~//Music/drift".into();
    assert_eq!(
        audio.download_directory().unwrap(),
        home.join("Music/drift")
    );
    audio.download_dir = "music/downloads".into();
    assert_eq!(
        audio.download_directory().unwrap(),
        std::env::current_dir().unwrap().join("music/downloads")
    );
    let absolute = std::env::temp_dir().join("drift music");
    audio.download_dir = absolute.to_str().unwrap().into();
    assert_eq!(audio.download_directory().unwrap(), absolute);
    for invalid in ["", " \t\n", "~user", "~user/music"] {
        audio.download_dir = invalid.into();
        assert!(audio.download_directory().is_err(), "{invalid:?}");
    }
    let c: Config = toml::from_str("[audio]\ndownload = true").unwrap();
    assert_eq!(c.audio.download_dir, "~/Music/drift");
}

#[test]
fn download_directory_roundtrip() {
    for dir in [
        "~/Music/drift",
        "relative music/日本語",
        "C:\\Users\\Music\\drift",
        "music/\"quoted\"/back\\slash\twith\nnewline\rand\0null",
        "'''triple single quotes''' and \"\"\"double quotes\"\"\"",
    ] {
        let audio = Audio {
            download_dir: dir.into(),
            ..Audio::default()
        };
        let text = Config::render(
            &Playback::default(),
            &Artist::default(),
            &Ui::default(),
            &Discord::default(),
            &Lastfm::default(),
            &Listenbrainz::default(),
            &audio,
        );
        let c: Config = toml::from_str(&text).unwrap();
        assert_eq!(c.audio.download_dir, dir);
    }
}

#[test]
fn audio_roundtrip() {
    let a = Audio {
        download: true,
        download_max_minutes: 30,
        cookies_from_browser: "chrome".into(),
        stream_client: "android_vr".into(),
        ..Audio::default()
    };
    let text = Config::render(
        &Playback::default(),
        &Artist::default(),
        &Ui::default(),
        &Discord::default(),
        &Lastfm::default(),
            &Listenbrainz::default(),
        &a,
    );
    let c: Config = toml::from_str(&text).unwrap();
    assert!(c.audio.download);
    assert_eq!(c.audio.download_max_minutes, 30);
    assert_eq!(c.audio.cookies(), Some("chrome"));
    assert_eq!(c.audio.stream_client(), Some("android_vr"));
}
