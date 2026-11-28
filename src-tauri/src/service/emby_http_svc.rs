use std::{collections::HashMap, time::Duration};

use reqwest::header::{self, HeaderMap, HeaderValue};
use reqwest_middleware::{ClientWithMiddleware, RequestBuilder};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::{
    config::{app_state::AppState, http_pool},
    controller::emby_http_ctl::{EmbyAuthenticateByNameParam, EmbyCountParam, EmbyEpisodesParam, EmbyGetContinuePlayListParam, EmbyGetFavoriteListParam, EmbyGetMediaLibraryChildLatestParam, EmbyGetMediaLibraryChildParam, EmbyGetMediaLibraryListParam, EmbyGetServerInfoParam, EmbyHideFromResumeParam, EmbyItemsParam, EmbyLogoutParam, EmbyNextUpParam, EmbyPlaybackInfoParam, EmbyPlayedParam, EmbySearchParam, EmbySeasonsParam, EmbyStarParam, EmbyUnplayedParam, EmbyUnstarParam},
    mapper::{emby_server_mapper::{self, EmbyServer}, global_config_mapper, proxy_server_mapper}
};

fn join_emby_url(base_url: &str, endpoint: &str) -> String {
    format!("{}/{}", base_url.trim_end_matches('/'), endpoint.trim_start_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_configured_emby_base_and_endpoint() {
        for (base_url, endpoint, expected) in [
            ("https://media.example", "System/Info/Public", "https://media.example/System/Info/Public"),
            ("https://media.example/", "/System/Info/Public", "https://media.example/System/Info/Public"),
            ("https://media.example/gateway/media///", "///Videos/1/stream?Static=true", "https://media.example/gateway/media/Videos/1/stream?Static=true"),
            ("https://proxy.example/https://media.example/custom/", "/Items/1/Images/Primary", "https://proxy.example/https://media.example/custom/Items/1/Images/Primary"),
        ] {
            assert_eq!(join_emby_url(base_url, endpoint), expected);
        }
    }

    fn server_at(base: &str) -> EmbyServer {
        EmbyServer {
            reverse_base_url: Some(base.to_string()),
            user_id: Some("user-id".to_string()),
            client: Some("loemby".to_string()),
            device: Some("Test Desktop".to_string()),
            device_id: Some("test-device".to_string()),
            client_version: Some("1".to_string()),
            auth_token: Some("test-token".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn identifies_emby_and_both_jellyfin_types() {
        for (json, configured, expected) in [
            (r#"{"ProductName":"Jellyfin Server","Version":"12.4.0"}"#, None, Some("Jellyfin12")),
            (r#"{"productName":"Jellyfin","version":"10.11.0"}"#, None, Some("Jellyfin")),
            (r#"{"ProductName":"Emby Server","Version":"4.9.0"}"#, None, Some("Emby")),
            (r#"{"Version":"12.4.0"}"#, Some("Jellyfin"), Some("Jellyfin12")),
            (r#"{"Version":"10.11.0"}"#, Some("Jellyfin12"), Some("Jellyfin")),
            (r#"{"Version":null}"#, Some("Jellyfin12"), Some("Jellyfin12")),
            (r#"{"Version":"12.4.0"}"#, Some("Emby"), Some("Emby")),
            (r#"{"ServerName":"Jellyfin Server","Version":"12.4.0"}"#, None, None),
        ] {
            let info: PublicServerInfo = serde_json::from_str(json).unwrap();
            assert_eq!(info.server_type(configured), expected, "{json}");
        }
    }

    #[test]
    fn preserves_legacy_routes_and_moves_jellyfin_user_ids_to_queries() {
        let server = server_at("https://media.example/prefix/");
        for (legacy, jellyfin) in [
            ("Items", "Items"), ("Items/item", "Items/item"), ("Views", "UserViews"),
            ("Items/Latest", "Items/Latest"), ("Items/Resume", "UserItems/Resume"),
            ("FavoriteItems/item", "UserFavoriteItems/item"), ("PlayedItems/item", "UserPlayedItems/item"),
        ] {
            assert_eq!(user_url(&server, false, legacy, jellyfin).unwrap().path(), format!("/prefix/Users/user-id/{legacy}"));
            let url = user_url(&server, true, legacy, jellyfin).unwrap();
            assert_eq!(url.path(), format!("/prefix/{jellyfin}"));
            assert_eq!(url.query(), Some("userId=user-id"));
        }
    }

    #[tokio::test]
    async fn jellyfin_and_emby_login_with_dual_headers_and_probe_only_without_type() {
        use axum::{Router, body::Bytes, http::{Method, StatusCode, Uri}, routing::any};
        use tokio::time::timeout;

        let (sender, mut receiver) = tokio::sync::mpsc::channel(4);
        let router = Router::new().fallback(any(move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
            let sender = sender.clone();
            async move {
                let response = match uri.path() {
                    "/media/System/Info/Public" => (StatusCode::OK, r#"{"ProductName":"Jellyfin Server","Version":"12.4.0"}"#),
                    "/media/Users/AuthenticateByName" => (StatusCode::OK, r#"{"AccessToken":"test-token"}"#),
                    "/media/Sessions/Logout" => (StatusCode::NO_CONTENT, ""),
                    _ => (StatusCode::NOT_FOUND, ""),
                };
                sender.send((method, uri, headers, body)).await.unwrap();
                response
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/media/", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let client = reqwest_middleware::ClientBuilder::new(reqwest::Client::builder().no_proxy().build().unwrap()).build();
        let mut server = server_at(&base);
        server.username = Some("test".to_string());
        server.password = Some("test".to_string());

        assert_eq!(read_server_type(&server, &client).await.unwrap().as_deref(), Some("Jellyfin12"));
        assert_eq!(send_login(&server, &client).await.unwrap(), r#"{"AccessToken":"test-token"}"#);
        let (method, uri, headers, _) = timeout(Duration::from_secs(5), receiver.recv()).await.unwrap().unwrap();
        assert_eq!(method, Method::GET);
        assert_eq!(uri.path(), "/media/System/Info/Public");
        assert!(!headers.contains_key(header::AUTHORIZATION));
        assert!(!headers.contains_key("x-emby-token"));
        assert_eq!(headers[header::ACCEPT], API_JSON_ACCEPT);

        server.server_type = Some("Emby".to_string());
        assert_eq!(read_server_type(&server, &client).await.unwrap().as_deref(), Some("Emby"));
        assert_eq!(send_login(&server, &client).await.unwrap(), r#"{"AccessToken":"test-token"}"#);
        for _ in 0..2 {
            let (method, uri, headers, body) = timeout(Duration::from_secs(5), receiver.recv()).await.unwrap().unwrap();
            assert_eq!(method, Method::POST);
            assert_eq!(uri.path(), "/media/Users/AuthenticateByName");
            assert_eq!(headers[header::ACCEPT], API_JSON_ACCEPT);
            assert_eq!(headers[header::AUTHORIZATION], r#"MediaBrowser Client="loemby", Device="Test%20Desktop", DeviceId="test-device", Version="1""#);
            assert_eq!(headers["x-emby-authorization"], r#"Emby Client="loemby", Device="Test Desktop", DeviceId="test-device", Version="1""#);
            assert!(!headers.contains_key("x-emby-token"));
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&body).unwrap(), serde_json::json!({"Username":"test","Pw":"test"}));
        }
        assert!(receiver.try_recv().is_err(), "a saved type should not send a discovery request");

        let result = send(client.post(join_emby_url(&base, "Sessions/Logout"))
            .headers(api_headers(&server, false).unwrap())).await.unwrap();
        assert!(result.is_empty());
        let (method, uri, headers, body) = timeout(Duration::from_secs(5), receiver.recv()).await.unwrap().unwrap();
        assert_eq!(method, Method::POST);
        assert_eq!(uri.path(), "/media/Sessions/Logout");
        assert!(headers[header::AUTHORIZATION].to_str().unwrap().ends_with(r#"Token="test-token""#));
        assert_eq!(headers["x-emby-token"], "test-token");
        assert_eq!(headers["x-emby-device-name"], "Test Desktop");
        assert!(body.is_empty());
        task.abort();
    }

    #[test]
    fn handles_nullable_jellyfin_playback_info_and_builds_static_stream_url() {
        let error: PlaybackInfo = serde_json::from_str(r#"{"ErrorCode":"NoCompatibleStream","PlaySessionId":null,"MediaSources":null}"#).unwrap();
        assert_eq!(error.error_code.as_deref(), Some("NoCompatibleStream"));
        assert!(error.media_sources.is_empty());
        let info: PlaybackInfo = serde_json::from_str(r#"{"PlaySessionId":null,"MediaSources":[{"Id":"source&id","Name":null,"Container":null,"MediaStreams":null}]}"#).unwrap();
        let media_source = &info.media_sources[0];
        assert!(media_source.media_streams.is_empty());
        let mut param = EmbyGetVideoStreamUrlParam {
            emby_server_id: "server".to_string(), item_id: "item".to_string(), container: "mkv".to_string(),
            media_source_id: media_source.id.clone(), play_session_id: info.play_session_id,
        };
        assert_eq!(video_stream_url("https://media.example/prefix/", &param, true).unwrap(),
            "https://media.example/prefix/Videos/item/stream?static=true&mediaSourceId=source%26id");
        param.media_source_id.clear();
        assert_eq!(video_stream_url("https://media.example", &param, true).unwrap(),
            "https://media.example/Videos/item/stream?static=true");
        param.media_source_id = "source".to_string();
        param.play_session_id = Some("session".to_string());
        assert_eq!(video_stream_url("https://media.example/emby", &param, false).unwrap(),
            "https://media.example/emby/Videos/item/stream.mkv?Static=true&mediaSourceId=source&playSessionId=session");
    }

    #[test]
    fn resolves_jellyfin_subtitles_without_duplicating_prefixes() {
        let base = "https://media.example/prefix";
        for route in ["/Videos/item/source/Subtitles/3/Stream.srt", "/prefix/Videos/item/source/Subtitles/3/Stream.srt"] {
            let stream: MediaStream = serde_json::from_value(serde_json::json!({
                "Type": "Subtitle", "Index": 3, "DeliveryMethod": "External", "DeliveryUrl": route,
            })).unwrap();
            assert_eq!(jellyfin_subtitle_url(base, "item", "source", &stream).unwrap().unwrap(),
                "https://media.example/prefix/Videos/item/source/Subtitles/3/Stream.srt");
        }
        let stream: MediaStream = serde_json::from_str(r#"{"Type":"Subtitle","Index":3,"IsExternal":true,"Codec":"subrip"}"#).unwrap();
        assert_eq!(jellyfin_subtitle_url(base, "item", "source", &stream).unwrap().unwrap(),
            "https://media.example/prefix/Videos/item/source/Subtitles/3/Stream.srt");
        assert!(same_media_origin(base, "https://media.example:443/prefix/Videos/item/stream"));
        assert!(!same_media_origin(base, "http://media.example/prefix/Videos/item/stream"));
        assert!(!same_media_origin(base, "https://cdn.example/Videos/item/stream"));
    }

}

const API_JSON_ACCEPT: &str = r#"application/json; profile="PascalCase", application/json;q=0.9"#;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PublicServerInfo {
    #[serde(alias = "productName")]
    product_name: Option<String>,
    #[serde(alias = "version")]
    version: Option<String>,
}

impl PublicServerInfo {
    fn server_type(&self, configured: Option<&str>) -> Option<&'static str> {
        let product_name = self.product_name.as_deref().unwrap_or_default();
        match configured {
            Some("Emby") => Some("Emby"),
            Some("Jellyfin" | "Jellyfin12") => {
                if self.major_version().is_none() && configured == Some("Jellyfin12") {
                    Some("Jellyfin12")
                } else {
                    Some(self.jellyfin_type())
                }
            }
            _ if product_name.eq_ignore_ascii_case("Jellyfin Server") || product_name.eq_ignore_ascii_case("Jellyfin") => Some(self.jellyfin_type()),
            _ if product_name.eq_ignore_ascii_case("Emby Server") || product_name.eq_ignore_ascii_case("Emby") => Some("Emby"),
            _ => None,
        }
    }

    fn major_version(&self) -> Option<u32> {
        self.version.as_deref()?.split('.').next()?.parse().ok()
    }

    fn jellyfin_type(&self) -> &'static str {
        if self.major_version() == Some(12) { "Jellyfin12" } else { "Jellyfin" }
    }
}

fn api_base(server: &EmbyServer) -> anyhow::Result<&str> {
    server.reverse_base_url.as_deref().ok_or_else(|| anyhow::anyhow!("emby_server base_url not found"))
}

fn user_agent_headers(server: &EmbyServer) -> anyhow::Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(header::USER_AGENT, HeaderValue::from_str(server.user_agent.as_deref().unwrap_or_default())?);
    Ok(headers)
}

pub fn auth_headers(server: &EmbyServer, login: bool) -> anyhow::Result<HeaderMap> {
    let mut headers = user_agent_headers(server)?;
    let client = server.client.as_deref().unwrap_or_default();
    let device = server.device.as_deref().unwrap_or_default();
    let device_id = server.device_id.as_deref().unwrap_or_default();
    let version = server.client_version.as_deref().unwrap_or_default();
    let encode = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20");
    let mut authorization = format!(r#"MediaBrowser Client="{}", Device="{}", DeviceId="{}", Version="{}""#,
        encode(client), encode(device), encode(device_id), encode(version));
    if login {
        let legacy = format!(r#"Emby Client="{}", Device="{}", DeviceId="{}", Version="{}""#, client, device, device_id, version);
        let mut value = HeaderValue::from_str(&legacy)?;
        value.set_sensitive(true);
        headers.insert("X-Emby-Authorization", value);
    } else {
        let token = server.auth_token.as_deref().ok_or_else(|| anyhow::anyhow!("emby_server auth_token not found"))?;
        authorization.push_str(&format!(r#", Token="{}""#, encode(token)));
        let mut value = HeaderValue::from_str(token)?;
        value.set_sensitive(true);
        headers.insert("X-Emby-Token", value);
        headers.insert("X-Emby-Client", HeaderValue::from_str(client)?);
        headers.insert("X-Emby-Device-Name", HeaderValue::from_str(device)?);
        headers.insert("X-Emby-Device-Id", HeaderValue::from_str(device_id)?);
        headers.insert("X-Emby-Client-Version", HeaderValue::from_str(version)?);
    }
    let mut value = HeaderValue::from_str(&authorization)?;
    value.set_sensitive(true);
    headers.insert(header::AUTHORIZATION, value);
    Ok(headers)
}

async fn send(builder: RequestBuilder) -> anyhow::Result<String> {
    let response = builder.send().await?;
    tracing::debug!("Emby API {} {}", response.status(), response.url());
    if !response.status().is_success() {
        anyhow::bail!("{}", response.status());
    }
    Ok(response.text().await?)
}

async fn fetch_server_info(server: &EmbyServer, client: &ClientWithMiddleware) -> anyhow::Result<String> {
    let url = join_emby_url(api_base(server)?, "System/Info/Public");
    send(client.get(url).headers(user_agent_headers(server)?).header(header::ACCEPT, API_JSON_ACCEPT)).await
}

async fn read_server_type(server: &EmbyServer, client: &ClientWithMiddleware) -> anyhow::Result<Option<String>> {
    if server.server_type.is_some() {
        return Ok(server.server_type.clone());
    }
    let text = tokio::time::timeout(Duration::from_secs(5), fetch_server_info(server, client)).await??;
    let info: PublicServerInfo = serde_json::from_str(&text)?;
    Ok(info.server_type(None).map(str::to_string))
}

async fn save_server_type(server: &EmbyServer, server_type: Option<&str>, state: &tauri::State<'_, AppState>) -> anyhow::Result<()> {
    if let Some(server_type) = server_type.filter(|value| Some(*value) != server.server_type.as_deref()) {
        emby_server_mapper::update_by_id(EmbyServer {
            id: server.id.clone(),
            server_type: Some(server_type.to_string()),
            ..Default::default()
        }, state).await?;
    }
    Ok(())
}

async fn browse_client(server: &EmbyServer, state: &tauri::State<'_, AppState>) -> anyhow::Result<ClientWithMiddleware> {
    let proxy_url = proxy_server_mapper::get_browse_proxy_url(server.browse_proxy_id.clone(), state).await;
    http_pool::get_emby_api_http_client(proxy_url, state).await
}

async fn ensure_server_type(server: &EmbyServer, client: &ClientWithMiddleware, state: &tauri::State<'_, AppState>) -> anyhow::Result<Option<String>> {
    let server_type = read_server_type(server, client).await?;
    save_server_type(server, server_type.as_deref(), state).await?;
    Ok(server_type)
}

async fn api_client(server: &EmbyServer, state: &tauri::State<'_, AppState>) -> anyhow::Result<(ClientWithMiddleware, bool)> {
    let client = browse_client(server, state).await?;
    let server_type = match ensure_server_type(server, &client, state).await {
        Ok(server_type) => server_type,
        Err(err) => {
            // 旧配置的公共信息暂不可用时，仍可用已有的 token 访问旧版服务。
            tracing::debug!("获取服务器类型失败: {}", err);
            None
        }
    };
    Ok((client, server_type.as_deref() == Some("Jellyfin12")))
}

fn api_headers(server: &EmbyServer, login: bool) -> anyhow::Result<HeaderMap> {
    let mut headers = auth_headers(server, login)?;
    headers.insert(header::ACCEPT, HeaderValue::from_static(API_JSON_ACCEPT));
    Ok(headers)
}

fn user_url(server: &EmbyServer, jellyfin12: bool, legacy: &str, jellyfin: &str) -> anyhow::Result<Url> {
    let user_id = server.user_id.as_deref().ok_or_else(|| anyhow::anyhow!("emby_server user_id not found"))?;
    if jellyfin12 {
        let mut url = Url::parse(&join_emby_url(api_base(server)?, jellyfin))?;
        url.query_pairs_mut().append_pair("userId", user_id);
        Ok(url)
    } else {
        Ok(Url::parse(&join_emby_url(api_base(server)?, &format!("Users/{}/{}", user_id, legacy)))?)
    }
}

pub async fn get_server_info(param: EmbyGetServerInfoParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = emby_server_mapper::get_cache(&param.emby_server_id, state).await.ok_or_else(|| anyhow::anyhow!("emby_server not found"))?;
    let client = browse_client(&server, state).await?;
    let text = fetch_server_info(&server, &client).await?;
    let info: PublicServerInfo = serde_json::from_str(&text)?;
    save_server_type(&server, info.server_type(server.server_type.as_deref()), state).await?;
    Ok(text)
}

async fn send_login(server: &EmbyServer, client: &ClientWithMiddleware) -> anyhow::Result<String> {
    let url = join_emby_url(api_base(server)?, "Users/AuthenticateByName");
    let username = server.username.as_deref().ok_or_else(|| anyhow::anyhow!("用户名不能为空"))?;
    let body = serde_json::json!({ "Username": username, "Pw": server.password.as_deref().unwrap_or_default() });
    send(client.post(url).headers(api_headers(server, true)?)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8")
        .body(body.to_string())).await
}

pub async fn authenticate_by_name(param: EmbyAuthenticateByNameParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = emby_server_mapper::get_cache(&param.emby_server_id, state).await.ok_or_else(|| anyhow::anyhow!("emby_server not found"))?;
    let client = browse_client(&server, state).await?;
    ensure_server_type(&server, &client, state).await?;
    send_login(&server, &client).await
}

pub async fn logout(param: EmbyLogoutParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), "Sessions/Logout"))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client.post(url).headers(headers);
    let builder = if jellyfin12 { builder } else {
        builder.header(header::CONTENT_TYPE, "application/json; charset=UTF-8").body("{}")
    };
    send(builder).await
}

pub async fn search(param: EmbySearchParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = user_url(&emby_server, jellyfin12, "Items", "Items")?;
    url.query_pairs_mut()
        .append_pair("SearchTerm", &param.search_str)
        .append_pair("IncludeItemTypes", &param.item_types.join(","))
        .append_pair("Recursive", "true")
        .append_pair("Fields", if jellyfin12 { "MediaSources" } else { "AlternateMediaSources,MediaSources,ProductionYear,EndDate" })
        .append_pair("StartIndex", &param.start_index.to_string())
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn get_continue_play_list(param: EmbyGetContinuePlayListParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = user_url(&emby_server, jellyfin12, "Items/Resume", "UserItems/Resume")?;
    if !jellyfin12 {
        url.query_pairs_mut().append_pair("Recursive", "true");
    }
    url.query_pairs_mut()
        .append_pair("MediaTypes", "Video")
        .append_pair("StartIndex", &param.start_index.to_string())
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn get_favorite_list(param: EmbyGetFavoriteListParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = user_url(&emby_server, jellyfin12, "Items", "Items")?;
    url.query_pairs_mut()
        .append_pair("Recursive", "true")
        .append_pair("Filters", "IsFavorite")
        .append_pair("IncludeItemTypes", "Episode,Series,Movie,Season")
        .append_pair("Fields", if jellyfin12 { "MediaSources,Overview" } else { "AlternateMediaSources,MediaSources,ProductionYear,EndDate,Overview" })
        .append_pair("StartIndex", &param.start_index.to_string())
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn next_up(param: EmbyNextUpParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), "Shows/NextUp"))?;
    url.query_pairs_mut()
        .append_pair("Fields", if jellyfin12 { "MediaSources" } else { "AlternateMediaSources,MediaSources" })
        .append_pair("UserId", &emby_server.user_id.clone().unwrap())
        .append_pair("SeriesId", &param.series_id)
        .append_pair("StartIndex", &param.start_index.to_string())
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn get_media_library_list(param: EmbyGetMediaLibraryListParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, "Views", "UserViews")?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn get_media_library_child_latest(param: EmbyGetMediaLibraryChildLatestParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = user_url(&emby_server, jellyfin12, "Items/Latest", "Items/Latest")?;
    url.query_pairs_mut()
        .append_pair("ParentId", &param.parent_id)
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn get_media_library_child(param: EmbyGetMediaLibraryChildParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = user_url(&emby_server, jellyfin12, "Items", "Items")?;
    url.query_pairs_mut()
        .append_pair("Recursive", "true")
        .append_pair("IncludeItemTypes", "Series,Movie")
        .append_pair("ParentId", &param.parent_id)
        .append_pair("StartIndex", &param.start_index.to_string())
        .append_pair("Limit", &param.limit.to_string());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn count(param: EmbyCountParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, _) = api_client(&emby_server, state).await?;
    let mut url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), "Items/Counts"))?;
    url.query_pairs_mut()
        .append_pair("UserId", &emby_server.user_id.as_ref().unwrap());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn items(param: EmbyItemsParam, state: &tauri::State<'_, AppState>, use_cache: bool) -> anyhow::Result<String> {
    let cache_key = format!("{}-{}", param.emby_server_id, param.item_id);
    if use_cache {
        if let Some(cache) = state.emby_http_cache.read().await.get(&cache_key) {
            return Ok(cache.clone());
        }
    }
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, &format!("Items/{}", param.item_id), &format!("Items/{}", param.item_id))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    let text = send(builder).await?;
    state.emby_http_cache.write().await.insert(cache_key, text.clone());
    Ok(text)
}

pub async fn seasons(param: EmbySeasonsParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), &format!("Shows/{}/Seasons", param.series_id)))?;
    url.query_pairs_mut()
        .append_pair("Fields", if jellyfin12 { "Overview" } else { "ProductionYear,Overview" })
        .append_pair("UserId", &emby_server.user_id.as_ref().unwrap());
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn episodes(param: EmbyEpisodesParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), &format!("Shows/{}/Episodes", param.series_id)))?;
    if !jellyfin12 || !param.season_id.is_empty() {
        url.query_pairs_mut().append_pair("SeasonId", &param.season_id);
    }
    url.query_pairs_mut().append_pair("UserId", emby_server.user_id.as_deref().unwrap());
    if param.extend_fields != Some(false) {
        url.query_pairs_mut().append_pair("Fields", if jellyfin12 { "MediaSources" } else { "AlternateMediaSources,MediaSources" });
    }
    if let Some(start_index) = param.start_index { url.query_pairs_mut().append_pair("StartIndex", &start_index.to_string()); };
    if let Some(limit) = param.limit { url.query_pairs_mut().append_pair("Limit", &limit.to_string()); };
    if let Some(start_item_id) = param.start_item_id { url.query_pairs_mut().append_pair("StartItemId", &start_item_id.to_string()); };
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .get(url)
        .headers(headers);
    send(builder).await
}

pub async fn playback_info(param: EmbyPlaybackInfoParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    Ok(playback_info_with_profile(param, state).await?.0)
}

pub async fn playback_info_with_profile(param: EmbyPlaybackInfoParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<(String, bool)> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let is_playback = global_config_mapper::get_cache("play_param_IsPlayback", state).await;
    let url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), &format!("Items/{}/PlaybackInfo", param.item_id)))?;
    let mut body = serde_json::json!({
            "UserId": emby_server.user_id.clone().unwrap(),
            "IsPlayback": Some("true".to_string()) == is_playback || None == is_playback,
            "MaxStreamingBitrate": 1400000000,
            "MaxStaticBitrate": 1400000000,
            "MusicStreamingTranscodingBitrate": 1920000,
            "EnableDirectPlay": true,
            "EnableDirectStream": true,
            "EnableTranscoding": false,
            "DeviceProfile": {
                "DirectPlayProfiles": [
                    {
                        "Container": "",
                        "Type": "Video"
                    },
                    {
                        "Container": "",
                        "Type": "Audio"
                    }
                ]
            }
        });
    if jellyfin12 {
        let properties = body.as_object_mut().unwrap();
        properties.remove("IsPlayback");
        let static_bitrate = properties.remove("MaxStaticBitrate").unwrap();
        let music_bitrate = properties.remove("MusicStreamingTranscodingBitrate").unwrap();
        body["DeviceProfile"]["MaxStaticBitrate"] = static_bitrate;
        body["DeviceProfile"]["MusicStreamingTranscodingBitrate"] = music_bitrate;
    }
    let body = body.to_string();
    let mut headers = api_headers(&emby_server, false)?;
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=UTF-8"));

    let builder = client
        .post(url)
        .headers(headers)
        .body(body.clone());
    Ok((send(builder).await?, jellyfin12))
}

pub struct EmbyPlayingParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub media_source_id: String,
    pub play_session_id: Option<String>,
    pub position_ticks: u64,
}

async fn report_playback(param: EmbyPlayingParam, endpoint: &str, stopped: bool, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = emby_server_mapper::get_cache(&param.emby_server_id, state).await.ok_or_else(|| anyhow::anyhow!("emby_server not found"))?;
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let mut url = Url::parse(&join_emby_url(api_base(&emby_server)?, endpoint))?;
    let mut body = serde_json::json!({
        "ItemId": param.item_id,
        "MediaSourceId": param.media_source_id,
        "PlaySessionId": param.play_session_id,
        "PositionTicks": param.position_ticks,
    });
    if jellyfin12 {
        if param.media_source_id.is_empty() {
            body.as_object_mut().unwrap().remove("MediaSourceId");
        }
        if !stopped {
            body["PlayMethod"] = serde_json::json!("DirectPlay");
            body["CanSeek"] = serde_json::json!(true);
        }
    } else {
        url.query_pairs_mut()
            .append_pair("ItemId", &param.item_id)
            .append_pair("MediaSourceId", &param.media_source_id)
            .append_pair("PlayMethod", "DirectStream")
            .append_pair("PlaySessionId", param.play_session_id.as_deref().unwrap_or_default())
            .append_pair("PositionTicks", &param.position_ticks.to_string());
        body["PlayMethod"] = serde_json::json!("DirectStream");
    }
    let headers = api_headers(&emby_server, false)?;
    send(client.post(url).headers(headers)
        .header(header::CONTENT_TYPE, "application/json; charset=UTF-8").body(body.to_string())).await
}

pub async fn playing(param: EmbyPlayingParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    report_playback(param, "Sessions/Playing", false, state).await
}

pub async fn playing_progress(param: EmbyPlayingParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    report_playback(param, "Sessions/Playing/Progress", false, state).await
}

pub async fn playing_stopped(param: EmbyPlayingParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    report_playback(param, "Sessions/Playing/Stopped", true, state).await
}

pub async fn star(param: EmbyStarParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, &format!("FavoriteItems/{}", param.item_id), &format!("UserFavoriteItems/{}", param.item_id))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client.post(url).headers(headers);
    let builder = if jellyfin12 { builder } else {
        builder.header(header::CONTENT_TYPE, "application/json; charset=UTF-8").body("{}")
    };
    send(builder).await
}

pub async fn unstar(param: EmbyUnstarParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, &format!("FavoriteItems/{}", param.item_id), &format!("UserFavoriteItems/{}", param.item_id))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .delete(url)
        .headers(headers);
    send(builder).await
}

pub async fn played(param: EmbyPlayedParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, &format!("PlayedItems/{}", param.item_id), &format!("UserPlayedItems/{}", param.item_id))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client.post(url).headers(headers);
    let builder = if jellyfin12 { builder } else {
        builder.header(header::CONTENT_TYPE, "application/json; charset=UTF-8").body("{}")
    };
    send(builder).await
}

pub async fn unplayed(param: EmbyUnplayedParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server: emby_server_mapper::EmbyServer = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    let url = user_url(&emby_server, jellyfin12, &format!("PlayedItems/{}", param.item_id), &format!("UserPlayedItems/{}", param.item_id))?;
    let headers = api_headers(&emby_server, false)?;

    let builder = client
        .delete(url)
        .headers(headers);
    send(builder).await
}

pub async fn hide_from_resume(param: EmbyHideFromResumeParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let (client, jellyfin12) = api_client(&emby_server, state).await?;
    if jellyfin12 {
        anyhow::bail!("Jellyfin 12 不支持隐藏继续观看条目");
    }
    let url = url::Url::parse(&join_emby_url(emby_server.reverse_base_url.as_deref().unwrap(), &format!("Users/{}/Items/{}/HideFromResume", emby_server.user_id.clone().unwrap(), param.item_id)))?;
    let body = serde_json::json!({
            "Hide": param.hide,
        }).to_string();
    let mut headers = api_headers(&emby_server, false)?;
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=UTF-8"));

    let builder = client
        .post(url)
        .headers(headers)
        .body(body.clone());
    send(builder).await
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetDirectStreamUrlParam {
    pub emby_server_id: String,
    pub direct_stream_url: String,
}

pub async fn get_direct_stream_url(param: EmbyGetDirectStreamUrlParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let url = join_emby_url(emby_server.base_url.as_deref().unwrap(), &param.direct_stream_url);
    tracing::debug!("拼接播放地址 {}", url);
    Ok(url)
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetVideoStreamUrlParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub container: String,
    pub media_source_id: String,
    pub play_session_id: Option<String>,
}

fn video_stream_url(base: &str, param: &EmbyGetVideoStreamUrlParam, jellyfin12: bool) -> anyhow::Result<String> {
    if !jellyfin12 {
        return Ok(join_emby_url(base, &format!("Videos/{}/stream.{}?Static=true&mediaSourceId={}&playSessionId={}",
            param.item_id, param.container, param.media_source_id, param.play_session_id.as_deref().unwrap_or_default())));
    }
    let mut url = Url::parse(&join_emby_url(base, &format!("Videos/{}/stream", param.item_id)))?;
    url.query_pairs_mut().append_pair("static", "true");
    if !param.media_source_id.is_empty() {
        url.query_pairs_mut().append_pair("mediaSourceId", &param.media_source_id);
    }
    if let Some(session_id) = &param.play_session_id {
        url.query_pairs_mut().append_pair("playSessionId", session_id);
    }
    Ok(url.into())
}

pub async fn get_video_stream_url(param: EmbyGetVideoStreamUrlParam, jellyfin12: bool, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = emby_server_mapper::get_cache(&param.emby_server_id, state).await.ok_or_else(|| anyhow::anyhow!("emby_server not found"))?;
    video_stream_url(emby_server.base_url.as_deref().unwrap(), &param, jellyfin12)
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetAudioStreamUrlParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub media_source_item_id: Option<String>,
    pub media_streams_codec: Option<String>,
    pub media_streams_index: i32,
    pub media_streams_is_external: bool,
}

pub async fn get_audio_stream_url(param: EmbyGetAudioStreamUrlParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    if !param.media_streams_is_external {
        return Err(anyhow::anyhow!("media_streams audio not external"));
    }
    let media_id = if param.media_source_item_id.is_some() {param.media_source_item_id.unwrap()} else {param.item_id};
    let url = join_emby_url(emby_server.base_url.as_deref().unwrap(), &format!("Audio/{}/stream.{}?Static=true&AudioStreamIndex={}", media_id, param.media_streams_codec.unwrap_or("flac".to_string()), &param.media_streams_index.to_string()));
    tracing::debug!("拼接音频地址 {}", url);
    Ok(url)
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetSubtitleStreamUrlParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub media_source_id: String,
    pub media_source_item_id: Option<String>,
    pub media_streams_codec: Option<String>,
    pub media_streams_index: i32,
    pub media_streams_is_external: bool,
}

pub async fn get_subtitle_stream_url(param: EmbyGetSubtitleStreamUrlParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    if !param.media_streams_is_external {
        return Err(anyhow::anyhow!("media_streams Subtitles not external"));
    }
    let url = join_emby_url(emby_server.base_url.as_deref().unwrap(), &format!("Videos/{}/{}/Subtitles/{}/Stream.{}", param.item_id, param.media_source_id, param.media_streams_index, param.media_streams_codec.unwrap_or("flac".to_string())));
    tracing::debug!("拼接字幕地址 {}", url);
    Ok(url)
}

pub fn same_media_origin(base: &str, target: &str) -> bool {
    match (Url::parse(base), Url::parse(target)) {
        (Ok(base), Ok(target)) => matches!(target.scheme(), "http" | "https") && base.origin() == target.origin(),
        _ => false,
    }
}

pub fn jellyfin_subtitle_url(base: &str, item_id: &str, media_source_id: &str, stream: &MediaStream) -> anyhow::Result<Option<String>> {
    if stream.type_ != "Subtitle" || stream.index < 0 {
        return Ok(None);
    }
    if stream.delivery_method.as_deref() == Some("External") {
        if let Some(delivery_url) = stream.delivery_url.as_deref().filter(|url| !url.is_empty()) {
            let base_url = Url::parse(base)?;
            let prefix = base_url.path().trim_end_matches('/');
            let url = if let Ok(url) = Url::parse(delivery_url) {
                url
            } else if delivery_url.starts_with("//") || delivery_url.strip_prefix(prefix).is_some_and(|path| path.starts_with('/')) {
                base_url.join(delivery_url)?
            } else {
                Url::parse(&join_emby_url(base, delivery_url))?
            };
            if matches!(url.scheme(), "http" | "https") {
                return Ok(Some(url.into()));
            }
        }
    }
    if stream.is_external != Some(true) || media_source_id.is_empty() {
        return Ok(None);
    }
    let codec = match stream.codec.as_deref() {
        Some("subrip") => "srt",
        Some("webvtt") => "vtt",
        Some(codec) if !codec.is_empty() && codec.bytes().all(|c| c.is_ascii_alphanumeric()) => codec,
        _ => return Ok(None),
    };
    Ok(Some(join_emby_url(base, &format!("Videos/{}/{}/Subtitles/{}/Stream.{}", item_id, media_source_id, stream.index, codec))))
}

pub async fn get_image_url(emby_server_id: &str, item_id: &str, image_type: &str, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let emby_server = match emby_server_mapper::get_cache(emby_server_id, state).await {
        Some(emby_server) => emby_server,
        None => return Err(anyhow::anyhow!("emby_server not found")),
    };
    let url = join_emby_url(emby_server.base_url.as_deref().unwrap(), &format!("Items/{}/Images/{}", item_id, image_type));
    tracing::debug!("拼接图片地址 {}", url);
    Ok(url)
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbyPageList<T> {
    #[serde(rename = "TotalRecordCount")]
    pub total_record_count: u32,
    #[serde(rename = "Items")]
    pub items: Vec<T>,
}

fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn provider_ids<'de, D>(deserializer: D) -> Result<Option<HashMap<String, String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let ids = Option::<HashMap<String, Option<String>>>::deserialize(deserializer)?;
    Ok(ids.map(|ids| ids.into_iter().filter_map(|(key, value)| value.map(|value| (key, value))).collect()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeItem {
    #[serde(rename = "Id")]
    pub id: String,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Type")]
    pub type_: String,
    #[serde(rename = "SeriesId")]
    pub series_id: Option<String>,
    #[serde(rename = "SeriesName")]
    pub series_name: Option<String>,
    #[serde(rename = "SeasonId")]
    pub season_id: Option<String>,
    #[serde(rename = "SeasonName")]
    pub season_name: Option<String>,
    #[serde(rename = "ProviderIds", default, deserialize_with = "provider_ids")]
    pub provider_ids: Option<HashMap<String, String>>,
    #[serde(rename = "ExternalUrls")]
    pub external_urls: Option<Vec<ExternalUrl>>,
    #[serde(rename = "IndexNumber")]
    pub index_number: Option<u32>,
    #[serde(rename = "ParentIndexNumber")]
    pub parent_index_number: Option<u32>,
    #[serde(rename = "ProductionYear")]
    pub production_year: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesItem {
    #[serde(rename = "Id")]
    pub id: String,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "Type")]
    pub type_: String,
    #[serde(rename = "ProviderIds", default, deserialize_with = "provider_ids")]
    pub provider_ids: Option<HashMap<String, String>>,
    #[serde(rename = "ExternalUrls")]
    pub external_urls: Option<Vec<ExternalUrl>>,
}

// 定义外部链接结构体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalUrl {
    #[serde(rename = "Url", default, deserialize_with = "null_default")]
    pub url: String,
    #[serde(rename = "Name", default, deserialize_with = "null_default")]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackInfo {
    #[serde(rename = "PlaySessionId")]
    pub play_session_id: Option<String>,

    #[serde(rename = "MediaSources", default, deserialize_with = "null_default")]
    pub media_sources: Vec<MediaSource>,

    #[serde(rename = "ErrorCode")]
    pub error_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSource {
    #[serde(rename = "Id", default, deserialize_with = "null_default")]
    pub id: String,

    #[serde(rename = "ItemId")]
    pub item_id: Option<String>,

    #[serde(rename = "Name", default, deserialize_with = "null_default")]
    pub name: String,

    #[serde(rename = "RunTimeTicks")]
    pub run_time_ticks: Option<u64>,

    #[serde(rename = "Size")]
    pub size: Option<u64>,

    #[serde(rename = "Bitrate")]
    pub bitrate: Option<u64>,

    #[serde(rename = "DirectStreamUrl")]
    pub direct_stream_url: Option<String>,

    #[serde(rename = "MediaStreams", default, deserialize_with = "null_default")]
    pub media_streams: Vec<MediaStream>,

    #[serde(rename = "IsRemote")]
    pub is_remote: Option<bool>,

    #[serde(rename = "Path")]
    pub path: Option<String>,
    
    #[serde(rename = "Container", default, deserialize_with = "null_default")]
    pub container: String,

}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaStream {
    #[serde(rename = "DeliveryUrl")]
    pub delivery_url: Option<String>,

    #[serde(rename = "DeliveryMethod")]
    pub delivery_method: Option<String>,

    #[serde(rename = "Codec")]
    pub codec: Option<String>,

    #[serde(rename = "DisplayTitle")]
    pub display_title: Option<String>,

    #[serde(rename = "DisplayLanguage")]
    pub display_language: Option<String>,

    #[serde(rename = "Title")]
    pub title: Option<String>,

    #[serde(rename = "BitRate")]
    pub bit_rate: Option<u32>,

    #[serde(rename = "Height")]
    pub height: Option<u32>, // 有些媒体流（如音频）可能没有高度

    #[serde(rename = "Width")]
    pub width: Option<u32>, // 同上

    #[serde(rename = "Type")]
    pub type_: String,

    #[serde(rename = "Language")]
    pub language: Option<String>,

    #[serde(rename = "Index")]
    pub index: i32,

    #[serde(rename = "IsDefault")]
    pub is_default: Option<bool>,

    #[serde(rename = "IsExternal")]
    pub is_external: Option<bool>,
}