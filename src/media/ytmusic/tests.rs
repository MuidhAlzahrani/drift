use super::*;

fn run(text: &str) -> Value {
    json!({"text": {"runs": [{"text": text}]}})
}

#[test]
fn parses_song_item() {
    let resp = json!({"contents": {"shelf": [{"musicResponsiveListItemRenderer": {
        "playlistItemData": {"videoId": "dQw4w9WgXcQ"},
        "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": run("Never Gonna Give You Up")},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
                {"text": "Rick Astley"}, {"text": " • "},
                {"text": "Whenever You Need Somebody"}, {"text": " • "},
                {"text": "3:33"}
            ]}}}
        ]
    }}]}});
    let tracks = parse_search_response(&resp);
    assert_eq!(tracks.len(), 1);
    let t = &tracks[0];
    assert_eq!(t.id, "dQw4w9WgXcQ");
    assert_eq!(t.title, "Never Gonna Give You Up");
    assert_eq!(t.artist, "Rick Astley");
    assert_eq!(t.album.as_deref(), Some("Whenever You Need Somebody"));
    assert_eq!(t.duration, Some(213));
}

#[test]
fn parses_multi_artist_and_type_prefix() {
    let resp = json!([{"musicResponsiveListItemRenderer": {
        "overlay": {"watchEndpoint": {"videoId": "abcdefghijk"}},
        "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": run("Song")},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
                {"text": "Video"}, {"text": " • "},
                {"text": "A"}, {"text": " & "}, {"text": "B"}, {"text": " • "},
                {"text": "1.2M views"}, {"text": " • "}, {"text": "4:01"}
            ]}}}
        ]
    }}]);
    let t = &parse_search_response(&resp)[0];
    assert_eq!(t.artist, "A & B");
    assert_eq!(t.album, None);
    assert_eq!(t.duration, Some(241));
}

#[test]
fn keeps_linked_artist_runs_whole() {
    let link = |text: &str, id: &str| json!({"text": text, "navigationEndpoint": {"browseEndpoint": {"browseId": id}}});
    let resp = json!([{"musicResponsiveListItemRenderer": {
        "overlay": {"watchEndpoint": {"videoId": "abcdefghijk"}},
        "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": run("Song")},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [
                link("Tyler, The Creator", "UCaaaaaaaa"), {"text": " & "},
                link("Kali Uchis", "UCbbbbbbbb"), {"text": " • "},
                link("Album", "MPREb_cccc"), {"text": " • "}, {"text": "3:21"}
            ]}}}
        ]
    }}]);
    let t = &parse_search_response(&resp)[0];
    assert_eq!(t.artist, "Tyler, The Creator & Kali Uchis");
    assert_eq!(t.artists, ["Tyler, The Creator", "Kali Uchis"]);
    assert_eq!(t.album.as_deref(), Some("Album"));
}

#[test]
fn reads_ytdlp_artists_list() {
    let line =
        r#"{"id":"abcdefghijk","title":"T","artist":"A, B","artists":["A","B"],"duration":10}"#;
    let t = parse_ytdlp_lines(line);
    assert_eq!(t[0].artists, ["A", "B"]);
    assert_eq!(t[0].artist, "A, B");
}

#[test]
fn skips_items_without_video_id() {
    let resp = json!([{"musicResponsiveListItemRenderer": {
        "navigationEndpoint": {"browseId": "UC123"},
        "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": run("Artist")}]
    }}]);
    assert!(parse_search_response(&resp).is_empty());
}

#[test]
fn parses_ytdlp_output() {
    let text = r#"{"id":"dQw4w9WgXcQ","title":"Song","channel":"Rick - Topic","duration":213.0}
not json
{"id":"UCxxxxxxxxxxxxxxxxxxxxxx","title":"A channel"}
{"id":"dQw4w9WgXcQ","title":"dup"}"#;
    let t = parse_ytdlp_lines(text);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].artist, "Rick");
    assert_eq!(t[0].duration, Some(213));
}

#[test]
fn picks_artist_by_name() {
    let artist = |name: &str, id: &str| {
        json!({"musicResponsiveListItemRenderer": {
            "navigationEndpoint": {"browseEndpoint": {"browseId": id}},
            "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": run(name)}]
        }})
    };
    let resp = json!({"contents": [
        artist("Daft Punk Tribute", "UCaaa"),
        artist("Daft Punk", "UCbbb"),
    ]});
    assert_eq!(pick_artist_id(&resp, "daft punk").as_deref(), Some("UCbbb"));
    assert_eq!(pick_artist_id(&resp, "Other").as_deref(), Some("UCaaa"));
    assert_eq!(pick_artist_id(&json!([]), "x"), None);
}

#[test]
fn finds_continuation_tokens() {
    let old = json!({"musicShelfRenderer": {"contents": [], "continuations": [
        {"nextContinuationData": {"continuation": "abc%3D", "clickTrackingParams": "x"}}
    ]}});
    assert_eq!(find_continuation(&old).as_deref(), Some("abc%3D"));
    let new = json!([{"continuationItemRenderer": {"continuationEndpoint": {
        "continuationCommand": {"token": "def", "request": "CONTINUATION_REQUEST_TYPE_SEARCH"}
    }}}]);
    assert_eq!(find_continuation(&new).as_deref(), Some("def"));
    assert_eq!(find_continuation(&json!({"a": [1, 2]})), None);
}

#[test]
fn parses_radio_panel() {
    let item = |id: &str, title: &str, by: Value, len: &str| {
        json!({"playlistPanelVideoRenderer": {
            "videoId": id,
            "title": {"runs": [{"text": title}]},
            "longBylineText": {"runs": by},
            "lengthText": {"runs": [{"text": len}]},
        }})
    };
    let by = json!([{"text": "A"}, {"text": " & "}, {"text": "B"},
        {"text": " • "}, {"text": "Album"}, {"text": " • "}, {"text": "2019"}]);
    let resp = json!({"contents": [
        item("abcdefghijk", "One", by, "3:21"),
        {"playlistPanelVideoWrapperRenderer": {
            "primaryRenderer": item("bcdefghijkl", "Two", json!([{"text": "C"}]), "1:05"),
            "counterpart": [item("zzzzzzzzzzz", "Video", json!([{"text": "C"}]), "1:05")],
        }},
        item("abcdefghijk", "dup", json!([{"text": "A"}]), "3:21"),
    ]});
    let t = parse_radio_response(&resp);
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].artist, "A & B");
    assert_eq!(t[0].album.as_deref(), Some("Album"));
    assert_eq!(t[0].duration, Some(201));
    assert_eq!(t[1].id, "bcdefghijkl");
    assert_eq!(t[1].album, None);
}

#[test]
fn parses_album_and_playlist_results() {
    let row = |id: &str, title: &str, runs: Value| {
        json!({"musicResponsiveListItemRenderer": {
            "navigationEndpoint": {"browseEndpoint": {"browseId": id}},
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": run(title)},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}},
            ]
        }})
    };
    let resp = json!([
        row(
            "MPREb_abc",
            "Discovery",
            json!([{"text": "Album"}, {"text": " • "},
            {"text": "Daft Punk"}, {"text": " • "}, {"text": "2001"}])
        ),
        row(
            "VLPL123",
            "Mix",
            json!([{"text": "Playlist"}, {"text": " • "}, {"text": "Someone"}])
        ),
        row("UCartist", "Artist", json!([{"text": "Artist"}])),
    ]);
    let a = parse_collections(&resp, Kind::Album);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].title, "Discovery");
    assert_eq!(a[0].artist, "Daft Punk");
    assert_eq!(a[0].subtitle, "Daft Punk · 2001");
    let p = parse_collections(&resp, Kind::Playlist);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].browse_id, "VLPL123");
    assert_eq!(p[0].artist, "");
}

#[test]
fn parses_browse_tracks() {
    let resp = json!({"contents": [{"musicResponsiveListItemRenderer": {
        "playlistItemData": {"videoId": "abcdefghijk"},
        "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": run("One More Time")}],
        "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": run("5:20")}],
    }}]});
    let t = parse_browse(&resp, false);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].duration, Some(320));
    assert_eq!(t[0].artist, "Unknown artist");
}

fn playlist_page(start: usize, count: usize, next: Option<&str>) -> Value {
    let items: Vec<_> = (start..start + count)
        .map(|id| {
            json!({"musicResponsiveListItemRenderer": {
                "playlistItemData": {"videoId": format!("{id:011}")},
                "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": run("Song")}]
            }})
        })
        .collect();
    let mut page = json!({"contents": items});
    if let Some(next) = next {
        page["continuationCommand"] = json!({"token": next});
    }
    page
}

#[test]
fn browses_entire_playlist_beyond_old_limits() {
    let first = playlist_page(0, 50, Some("1"));
    let tracks = browse_pages(first, true, |token| {
        let page = token.parse::<usize>().unwrap();
        let next = (page < 7).then(|| (page + 1).to_string());
        Ok(playlist_page(page * 50, 50, next.as_deref()))
    })
    .unwrap();
    assert_eq!(tracks.len(), 400);
    assert_eq!(tracks.last().unwrap().id, "00000000399");
}

#[test]
fn playlist_page_errors_are_not_silent_partial_successes() {
    let first = playlist_page(0, 1, Some("next"));
    let result = browse_pages(first.clone(), true, |_| Err("offline".into()));
    assert!(result.unwrap_err().contains("offline"));
    let result = browse_pages(first, true, |_| Ok(playlist_page(1, 1, Some("next"))));
    assert!(result.unwrap_err().contains("repeated"));
}

#[test]
fn empty_playlist_pages_can_have_more_songs() {
    let tracks = browse_pages(playlist_page(0, 1, Some("empty")), true, |token| {
        Ok(match token {
            "empty" => playlist_page(1, 0, Some("last")),
            "last" => playlist_page(1, 1, None),
            _ => panic!("unexpected page"),
        })
    })
    .unwrap();
    assert_eq!(tracks.len(), 2);
}

#[test]
fn date_math() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(19_723), (2024, 1, 1));
}
