use super::*;
use super::view::wrap;

#[test]
fn wrap_breaks_long_words() {
    assert_eq!(wrap("aaaaaaaaaa bb", 4), vec!["aaaa", "aaaa", "aa", "bb"]);
}

#[test]
fn answers_render_into_a_valid_config() {
    let answers = Answers {
        accent: 2,
        volume: 35,
        restore: false,
        download: true,
        download_dir: "~/Songs".into(),
        cookies: 1,
        lastfm: true,
        api_key: " key ".into(),
        api_secret: "secret".into(),
        listenbrainz: true,
        lb_token: " tok ".into(),
        discord: true,
        client_id: "123456789012345678".into(),
        ..Answers::default()
    };
    let c: Config = toml::from_str(&answers.render()).unwrap();
    assert_eq!(c.ui.accent, Color::Magenta);
    assert_eq!(c.playback.volume, 35);
    assert!(!c.playback.restore_session);
    assert!(c.audio.download);
    assert_eq!(c.audio.download_dir, "~/Songs");
    assert_eq!(c.audio.cookies(), Some("firefox"));
    assert_eq!(c.lastfm.credentials(), Some(("key", "secret")));
    assert_eq!(c.listenbrainz.token(), Some("tok"));
    assert_eq!(c.discord.client_id, "123456789012345678");
}

#[test]
fn default_answers_match_default_config() {
    let c: Config = toml::from_str(&Answers::default().render()).unwrap();
    assert_eq!(c.ui.accent, Color::Cyan);
    assert_eq!(c.playback.volume, DEFAULT_VOLUME);
    assert!(c.playback.restore_session);
    assert!(!c.audio.download);
    assert_eq!(c.audio.download_dir, DEFAULT_DIR);
    assert_eq!(c.lastfm.credentials(), None);
    assert_eq!(c.listenbrainz.token(), None);
    assert!(c.discord.client_id.is_empty());
}
