use super::*;
use crate::service::emby_http_svc::PlaybackInfo;
use axum::{
    Router,
    body::Bytes,
    http::{StatusCode, Uri},
    routing::any,
};

const USER_ID: &str = "9fd2fb14-c4d4-4f63-9f23-1fd46205a712";
const ITEM_ID: &str = "842b32cb324e4f23aa35785e9aa1c33f";

fn server(base_url: &str) -> EmbyServer {
    EmbyServer {
        base_url: Some(base_url.into()),
        username: Some("test-user".into()),
        auth_token: Some("test-token".into()),
        user_id: Some(USER_ID.into()),
        client: Some("loemby".into()),
        client_version: Some("1.0".into()),
        device: Some("播放器,\"1\"".into()),
        device_id: Some("test-device".into()),
        user_agent: Some("loemby/1.0".into()),
        ..Default::default()
    }
}

#[test]
fn jellyfin_item_metadata_matches_the_existing_player_contract() {
    use crate::service::emby_http_svc::EpisodeItem;

    let item = json!({
        "Id": ITEM_ID, "Type": "Movie", "Name": null,
        "ExternalUrls": [{"Url": null}, {"Url": "https://example.com", "Name": null}],
        "MediaSources": [{"Id": "source", "Name": null, "MediaStreams": null}],
    });
    let text = normalize_item_response(&item.to_string()).unwrap();
    let parsed: EpisodeItem = serde_json::from_str(&text).unwrap();
    assert!(parsed.name.is_empty());
    let links = parsed.external_urls.unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].url, "https://example.com");
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["MediaSources"][0]["Name"], "");
    assert_eq!(parsed["MediaSources"][0]["MediaStreams"], json!([]));

    let page = json!({"Items": [item.clone()], "TotalRecordCount": 2, "StartIndex": 1});
    let page: Value = serde_json::from_str(&normalize_item_response(&page.to_string()).unwrap()).unwrap();
    assert_eq!(page["Items"][0], parsed);
    assert_eq!(page["TotalRecordCount"], 2);
    assert_eq!(page["StartIndex"], 1);
    let latest: Value = serde_json::from_str(&normalize_item_response(&json!([item]).to_string()).unwrap()).unwrap();
    assert_eq!(latest[0], parsed);
}

#[tokio::test]
async fn common_requests_use_jellyfin_paths_headers_and_bodies() {
    let (sender, mut received) = tokio::sync::mpsc::channel(1);
    let router = Router::new().fallback(any(move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
        let sender = sender.clone();
        async move {
            let (status, response) = match uri.path().split("/jellyfin/").last().unwrap() {
                "Items" => (StatusCode::OK, r#"{"Items":[],"TotalRecordCount":0}"#),
                "Users/AuthenticateByName" => (
                    StatusCode::OK,
                    r#"{"AccessToken":"test-token","User":{"Id":"9fd2fb14-c4d4-4f63-9f23-1fd46205a712"}}"#,
                ),
                "Sessions/Playing" | "Sessions/Playing/Progress" | "Sessions/Playing/Stopped" | "Sessions/Logout" => {
                    (StatusCode::NO_CONTENT, "")
                }
                user_item if user_item.starts_with("UserFavoriteItems/") => (StatusCode::OK, r#"{"IsFavorite":true}"#),
                user_item if user_item.starts_with("UserPlayedItems/") => (StatusCode::OK, r#"{"Played":false}"#),
                _ => (StatusCode::NOT_FOUND, ""),
            };
            sender.send((method, uri, headers, body)).await.unwrap();
            (status, response)
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let prefix = format!("http://{}/proxy/https://media.example/jellyfin", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let client = reqwest_middleware::ClientBuilder::new(
        reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(5)).build().unwrap(),
    )
    .build();
    let mut server = server("https://media.example/jellyfin/");
    server.reverse_base_url = Some(format!("{prefix}/"));

    let request = authenticate_by_name(&server).unwrap();
    let response = execute_request(request, &client).await.unwrap();
    assert_eq!(serde_json::from_str::<Value>(&response).unwrap()["User"]["Id"], USER_ID);
    let (method, uri, headers, body) = received.recv().await.unwrap();
    assert_eq!(method, Method::POST);
    assert_eq!(uri.path(), "/proxy/https://media.example/jellyfin/Users/AuthenticateByName");
    assert_eq!(headers[ACCEPT], r#"application/json; profile="PascalCase""#);
    let auth = headers[AUTHORIZATION].to_str().unwrap();
    assert!(auth.starts_with(r#"MediaBrowser Client="loemby", Device="%E6%92%AD%E6%94%BE%E5%99%A8%2C%221%22""#));
    assert!(!auth.contains("Token="));
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!({"Username":"test-user","Pw":""}));

    let request = search(
        &server,
        EmbySearchParam {
            emby_server_id: "local".into(),
            search_str: "剧 & C++".into(),
            item_types: vec!["Movie".into(), "Series".into()],
            start_index: 6,
            limit: 12,
        },
    )
    .unwrap();
    let response = execute_request(request, &client).await.unwrap();
    assert_eq!(serde_json::from_str::<Value>(&response).unwrap()["TotalRecordCount"], 0);
    let (method, uri, headers, body) = received.recv().await.unwrap();
    assert_eq!(method, Method::GET);
    assert_eq!(uri.path(), "/proxy/https://media.example/jellyfin/Items");
    let pairs =
        url::form_urlencoded::parse(uri.query().unwrap().as_bytes()).collect::<std::collections::HashMap<_, _>>();
    assert_eq!(pairs["userId"], USER_ID);
    assert_eq!(pairs["searchTerm"], "剧 & C++");
    assert_eq!(pairs["includeItemTypes"], "Movie,Series");
    assert_eq!(pairs["fields"], "MediaSources");
    assert_eq!(pairs["startIndex"], "6");
    assert_eq!(pairs["limit"], "12");
    assert!(headers[AUTHORIZATION].to_str().unwrap().ends_with(r#", Token="test-token""#));
    assert!(!headers.contains_key("x-emby-token"));
    assert!(body.is_empty());

    for (method, route, field) in
        [(Method::POST, "UserFavoriteItems", "IsFavorite"), (Method::DELETE, "UserPlayedItems", "Played")]
    {
        let (log_method, log_label) = match route {
            "UserFavoriteItems" if method == Method::POST => ("star", "收藏"),
            "UserFavoriteItems" => ("unstar", "取消收藏"),
            "UserPlayedItems" if method == Method::POST => ("played", "标记已播放"),
            _ => ("unplayed", "取消已播放"),
        };
        let request = user_item_state(&server, method.clone(), route, ITEM_ID, log_method, log_label).unwrap();
        let response = execute_request(request, &client).await.unwrap();
        assert!(serde_json::from_str::<Value>(&response).unwrap()[field].is_boolean());
        let (actual_method, uri, _, body) = received.recv().await.unwrap();
        assert_eq!(method, actual_method);
        assert_eq!(uri.path(), format!("/proxy/https://media.example/jellyfin/{route}/{ITEM_ID}"));
        assert_eq!(uri.query(), Some(format!("userId={USER_ID}").as_str()));
        assert!(body.is_empty());
    }

    for action in [None, Some("Progress"), Some("Stopped")] {
        let request = playback_report(&server, action, ITEM_ID, "source/1", "session/1", 90_000_000).unwrap();
        let response = execute_request(request, &client).await.unwrap();
        assert!(response.is_empty());
        let (method, uri, _, body) = received.recv().await.unwrap();
        assert_eq!(method, Method::POST);
        let suffix = action.map(|action| format!("/{action}")).unwrap_or_default();
        assert_eq!(uri.path(), format!("/proxy/https://media.example/jellyfin/Sessions/Playing{suffix}"));
        assert_eq!(uri.query(), None);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ItemId"], ITEM_ID);
        assert_eq!(body["MediaSourceId"], "source/1");
        assert_eq!(body["PlaySessionId"], "session/1");
        assert_eq!(body["PositionTicks"], 90_000_000);
        assert_eq!(
            body.get("PlayMethod").and_then(Value::as_str),
            (action != Some("Stopped")).then_some("DirectStream")
        );
    }

    let request = logout(&server).unwrap();
    assert!(execute_request(request, &client).await.unwrap().is_empty());
    let (method, uri, _, body) = received.recv().await.unwrap();
    assert_eq!(method, Method::POST);
    assert_eq!(uri.path(), "/proxy/https://media.example/jellyfin/Sessions/Logout");
    assert!(body.is_empty());
    task.abort();
}

#[test]
fn browse_uses_common_routes_without_empty_ids() {
    let server = server("https://media.example/");
    let episode_request = episodes(
        &server,
        EmbyEpisodesParam {
            emby_server_id: "local".into(),
            series_id: ITEM_ID.into(),
            season_id: String::new(),
            start_item_id: Some(String::new()),
            start_index: Some(0),
            limit: Some(12),
            extend_fields: Some(false),
        },
    )
    .unwrap();
    assert_eq!(episode_request.url.path(), format!("/Shows/{ITEM_ID}/Episodes"));
    assert_eq!(
        episode_request.url.query(),
        Some(format!("userId={USER_ID}&enableUserData=true&startIndex=0&limit=12").as_str())
    );
    let views = get_media_library_list(&server).unwrap();
    assert_eq!(views.url.path(), "/UserViews");
    let resume = get_continue_play_list(
        &server,
        EmbyGetContinuePlayListParam { emby_server_id: "local".into(), start_index: 0, limit: 12 },
    )
    .unwrap();
    assert_eq!(resume.url.path(), "/UserItems/Resume");
    assert!(!resume.url.query_pairs().any(|(key, _)| key == "recursive"));
    let public = get_server_info(&server).unwrap();
    assert_eq!(public.url.path(), "/System/Info/Public");
    assert!(!public.headers.contains_key(AUTHORIZATION));
}

#[test]
fn playback_info_supports_common_profile_and_nullable_fields() {
    let server = server("https://media.example/");
    let request = playback_info_request(&server, ITEM_ID).unwrap();
    assert_eq!(request.url.path(), format!("/Items/{ITEM_ID}/PlaybackInfo"));
    let body = request.body.unwrap();
    assert_eq!(body["UserId"], USER_ID);
    assert_eq!(body["EnableTranscoding"], false);
    assert_eq!(body["DeviceProfile"]["MaxStaticBitrate"], 1_400_000_000);
    for key in ["IsPlayback", "MaxStaticBitrate", "MusicStreamingTranscodingBitrate"] {
        assert!(body.get(key).is_none());
    }

    let full = r#"{"PlaySessionId":"sess","MediaSources":[{"Id":"source","Name":"4K","Container":"mkv","MediaStreams":[{"Type":"Subtitle","Index":2,"DeliveryUrl":"/Videos/id/source/Subtitles/2/Stream.srt"}]}]}"#;
    let parsed: PlaybackInfo = serde_json::from_str(&normalize_playback_info(full).unwrap()).unwrap();
    assert_eq!(parsed.play_session_id, "sess");
    assert_eq!(
        parsed.media_sources[0].media_streams[0].delivery_url.as_deref(),
        Some("/Videos/id/source/Subtitles/2/Stream.srt")
    );

    let nullable = r#"{"PlaySessionId":null,"MediaSources":[{"Id":null,"Name":null,"MediaStreams":null}]}"#;
    let parsed: PlaybackInfo = serde_json::from_str(&normalize_playback_info(nullable).unwrap()).unwrap();
    assert!(parsed.play_session_id.is_empty());
    assert!(parsed.media_sources[0].container.is_empty());
    assert!(parsed.media_sources[0].media_streams.is_empty());

    let error = r#"{"ErrorCode":"NoCompatibleStream"}"#;
    let parsed: PlaybackInfo = serde_json::from_str(&normalize_playback_info(error).unwrap()).unwrap();
    assert_eq!(parsed.error_code.as_deref(), Some("NoCompatibleStream"));
    assert!(parsed.media_sources.is_empty());
}

#[test]
fn media_urls_preserve_base_path_and_encode_stream_ids() {
    let server = server("https://media.example/jellyfin/");
    let video = get_video_stream_url(
        &server,
        EmbyGetVideoStreamUrlParam {
            emby_server_id: "local".into(),
            item_id: ITEM_ID.into(),
            media_source_id: "source&1".into(),
            play_session_id: String::new(),
            container: String::new(),
        },
    )
    .unwrap();
    assert_eq!(
        video,
        format!("https://media.example/jellyfin/Videos/{ITEM_ID}/stream?static=true&mediaSourceId=source%261")
    );
    let audio = get_audio_stream_url(
        &server,
        EmbyGetAudioStreamUrlParam {
            emby_server_id: "local".into(),
            item_id: ITEM_ID.into(),
            media_source_item_id: None,
            media_source_id: Some("source&1".into()),
            play_session_id: Some("session+1".into()),
            media_streams_codec: Some("flac".into()),
            media_streams_index: 3,
            media_streams_is_external: true,
        },
    )
    .unwrap();
    assert_eq!(
        audio,
        format!(
            "https://media.example/jellyfin/Audio/{ITEM_ID}/stream.flac?static=true&audioStreamIndex=3&mediaSourceId=source%261&playSessionId=session%2B1"
        )
    );
    let subtitle = get_subtitle_stream_url(
        &server,
        EmbyGetSubtitleStreamUrlParam {
            emby_server_id: "local".into(),
            item_id: ITEM_ID.into(),
            media_source_id: "source/1".into(),
            delivery_url: None,
            media_streams_codec: Some("ass".into()),
            media_streams_index: 2,
            media_streams_is_external: true,
        },
    )
    .unwrap();
    assert_eq!(subtitle, format!("https://media.example/jellyfin/Videos/{ITEM_ID}/source%2F1/Subtitles/2/Stream.ass"));
    for path in [
        "/Videos/123/stream", "Videos/123/stream", "/jellyfin/Videos/123/stream",
        "https://media.example/jellyfin/Videos/123/stream",
    ] {
        assert_eq!(get_direct_stream_url(&server, path).unwrap(), "https://media.example/jellyfin/Videos/123/stream");
    }
    assert_eq!(
        get_image_url(&server, ITEM_ID, "Primary").unwrap(),
        format!("https://media.example/jellyfin/Items/{ITEM_ID}/Images/Primary")
    );
}

#[test]
fn media_authentication_does_not_require_a_base_url() {
    let mut server = server("https://media.example/jellyfin");
    server.base_url = None;
    let headers = authorization_headers(&server, server.auth_token.as_deref());
    let authorization = &headers[AUTHORIZATION];
    assert!(authorization.is_sensitive());
    assert!(authorization.to_str().unwrap().ends_with(r#", Token="test-token""#));
}
