use reqwest::{
    Method, Url,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, USER_AGENT},
};
use serde_json::{Map, Value, json};

use crate::{
    config::{app_state::AppState, http_pool},
    controller::emby_http_ctl::{
        EmbyEpisodesParam, EmbyGetContinuePlayListParam, EmbyGetFavoriteListParam, EmbyGetMediaLibraryChildLatestParam,
        EmbyGetMediaLibraryChildParam, EmbySearchParam,
    },
    mapper::{emby_server_mapper::EmbyServer, proxy_server_mapper},
};

use super::emby_http_svc::{EmbyGetAudioStreamUrlParam, EmbyGetSubtitleStreamUrlParam, EmbyGetVideoStreamUrlParam};

fn user_agent_headers(server: &EmbyServer) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Some(value) = server.user_agent.as_deref() {
        if let Ok(user_agent) = HeaderValue::from_str(value) {
            headers.insert(USER_AGENT, user_agent);
        }
    }
    headers
}

pub(super) fn authorization_headers(server: &EmbyServer, token: Option<&str>) -> HeaderMap {
    fn encode(value: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(value.as_bytes()).collect();
        encoded.replace('+', "%20")
    }

    let device_id = match server.device_id.as_deref() {
        Some(id) => id,
        None => server.id.as_deref().unwrap(),
    };
    let mut authorization = format!(
        r#"MediaBrowser Client="{}", Device="{}", DeviceId="{}", Version="{}""#,
        encode(server.client.as_deref().unwrap()),
        encode(server.device.as_deref().unwrap()),
        encode(device_id),
        encode(server.client_version.as_deref().unwrap()),
    );
    if let Some(token) = token {
        if !token.is_empty() {
            authorization.push_str(&format!(r#", Token="{}""#, encode(token)));
        }
    }
    let mut header = HeaderValue::from_str(&authorization).unwrap();
    header.set_sensitive(true);
    let mut headers = user_agent_headers(server);
    headers.insert(AUTHORIZATION, header);
    headers
}

fn http_url(value: &str) -> anyhow::Result<Url> {
    let url = Url::parse(value)?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(anyhow::anyhow!("不支持的 Jellyfin URL 协议"));
    }
    Ok(url)
}

fn base_url(server: &EmbyServer) -> anyhow::Result<&str> {
    match server.base_url.as_deref() {
        Some(url) => Ok(url),
        None => Err(anyhow::anyhow!("Jellyfin 服务器地址未配置")),
    }
}

fn endpoint(base: &str, segments: &[&str]) -> anyhow::Result<Url> {
    let mut url = http_url(base.trim_end_matches('/'))?;
    {
        let mut path = match url.path_segments_mut() {
            Ok(path) => path,
            Err(_) => return Err(anyhow::anyhow!("无效的 Jellyfin 服务器地址")),
        };
        path.pop_if_empty();
        for segment in segments {
            path.push(segment);
        }
    }
    Ok(url)
}

pub(super) struct Request {
    method: Method,
    url: Url,
    headers: HeaderMap,
    body: Option<Value>,
    item_response: bool,
    log_method: &'static str,
    log_label: &'static str,
}

fn new_request(
    server: &EmbyServer, method: Method, path: &[&str], mut headers: HeaderMap,
    log_method: &'static str, log_label: &'static str,
) -> anyhow::Result<Request> {
    let base = base_url(server)?;
    let url = endpoint(server.reverse_base_url.as_deref().unwrap_or(base), path)?;
    headers.insert(ACCEPT, HeaderValue::from_static(r#"application/json; profile="PascalCase""#));
    Ok(Request { method, url, headers, body: None, item_response: false, log_method, log_label })
}

fn authenticated_request(
    server: &EmbyServer, method: Method, path: &[&str], log_method: &'static str, log_label: &'static str,
) -> anyhow::Result<Request> {
    let token = match server.auth_token.as_deref() {
        Some(token) if !token.is_empty() => token,
        _ => return Err(anyhow::anyhow!("请先登录 Jellyfin 服务器")),
    };
    let headers = authorization_headers(server, Some(token));
    new_request(server, method, path, headers, log_method, log_label)
}

fn user_request(
    server: &EmbyServer, method: Method, path: &[&str], log_method: &'static str, log_label: &'static str,
) -> anyhow::Result<Request> {
    let mut request = authenticated_request(server, method, path, log_method, log_label)?;
    if let Some(user_id) = server.user_id.as_deref() {
        if !user_id.is_empty() {
            request.url.query_pairs_mut().append_pair("userId", user_id);
        }
    }
    Ok(request)
}

fn items_request(
    server: &EmbyServer, path: &[&str], log_method: &'static str, log_label: &'static str,
) -> anyhow::Result<Request> {
    let mut request = user_request(server, Method::GET, path, log_method, log_label)?;
    request.item_response = true;
    Ok(request)
}

fn append_pagination(url: &mut Url, start_index: Option<u32>, limit: Option<u32>) -> anyhow::Result<()> {
    if let Some(start_index) = start_index {
        let start_index = i32::try_from(start_index)?;
        url.query_pairs_mut().append_pair("startIndex", &start_index.to_string());
    }
    if let Some(limit) = limit {
        let limit = i32::try_from(limit)?;
        url.query_pairs_mut().append_pair("limit", &limit.to_string());
    }
    Ok(())
}

async fn execute_request(
    request: Request, client: &reqwest_middleware::ClientWithMiddleware,
) -> anyhow::Result<String> {
    let Request { method, url, headers, body, item_response, log_method, log_label } = request;
    let body_text = body.as_ref().map(Value::to_string);
    let mut builder = client.request(method.clone(), url.clone()).headers(headers);
    if let Some(body) = body_text.as_deref() {
        builder = builder.header(CONTENT_TYPE, "application/json").body(body.to_owned());
    }
    let builder_print = match body_text.as_deref() {
        Some(body) => format!("{:?} {}", &builder, body),
        None => format!("{:?}", &builder),
    };
    let response = builder.send().await;
    let status = response.as_ref().map(|response| response.status().to_string());
    tracing::debug!(
        method = log_method,
        path = %url.path(),
        status = status.as_deref().unwrap_or("request_failed"),
        "{} request {} response {:?}",
        log_label,
        builder_print,
        &response,
    );
    let response = response?;
    if !response.status().is_success() {
        return Err(anyhow::anyhow!("Jellyfin {}: {}", url.path(), response.status()));
    }
    let text = response.text().await?;
    tracing::debug!(method = log_method, "{} response text {}", log_label, text);
    if item_response {
        return normalize_item_response(&text);
    }
    Ok(text)
}

pub(super) async fn send_jellyfin_request(
    request: Request, server: &EmbyServer, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let proxy_url = proxy_server_mapper::get_browse_proxy_url(server.browse_proxy_id.clone(), state).await;
    let client = http_pool::get_api_http_client(proxy_url, state).await?;
    execute_request(request, &client).await
}

pub(super) fn get_server_info(server: &EmbyServer) -> anyhow::Result<Request> {
    let headers = user_agent_headers(server);
    new_request(
        server, Method::GET, &["System", "Info", "Public"], headers,
        "get_server_info", "获取emby服务器信息",
    )
}

pub(super) fn authenticate_by_name(server: &EmbyServer) -> anyhow::Result<Request> {
    let username = match server.username.as_deref() {
        Some(name) if !name.is_empty() => name,
        _ => return Err(anyhow::anyhow!("请填写 Jellyfin 用户名")),
    };
    let headers = authorization_headers(server, None);
    let mut request = new_request(
        server, Method::POST, &["Users", "AuthenticateByName"], headers,
        "authenticate_by_name", "登录emby服务器",
    )?;
    request.body = Some(json!({"Username": username, "Pw": server.password.as_deref().unwrap_or_default()}));
    Ok(request)
}

pub(super) fn logout(server: &EmbyServer) -> anyhow::Result<Request> {
    authenticated_request(
        server, Method::POST, &["Sessions", "Logout"],
        "logout", "登出emby服务器",
    )
}

pub(super) fn search(server: &EmbyServer, param: EmbySearchParam) -> anyhow::Result<Request> {
    let types = param.item_types.join(",");
    let mut request = items_request(server, &["Items"], "search", "搜索媒体库")?;
    request.url.query_pairs_mut().append_pair("searchTerm", &param.search_str);
    if !types.is_empty() {
        request.url.query_pairs_mut().append_pair("includeItemTypes", &types);
    }
    request
        .url
        .query_pairs_mut()
        .append_pair("recursive", "true")
        .append_pair("fields", "MediaSources")
        .append_pair("enableUserData", "true");
    append_pagination(&mut request.url, Some(param.start_index), Some(param.limit))?;
    Ok(request)
}

pub(super) fn get_continue_play_list(
    server: &EmbyServer, param: EmbyGetContinuePlayListParam,
) -> anyhow::Result<Request> {
    let mut request = items_request(
        server, &["UserItems", "Resume"], "get_continue_play_list", "首页继续播放列表",
    )?;
    request.url.query_pairs_mut().append_pair("mediaTypes", "Video").append_pair("enableUserData", "true");
    append_pagination(&mut request.url, Some(param.start_index), Some(param.limit))?;
    Ok(request)
}

pub(super) fn get_favorite_list(server: &EmbyServer, param: EmbyGetFavoriteListParam) -> anyhow::Result<Request> {
    let mut request = items_request(server, &["Items"], "get_favorite_list", "收藏列表")?;
    request
        .url
        .query_pairs_mut()
        .append_pair("recursive", "true")
        .append_pair("isFavorite", "true")
        .append_pair("includeItemTypes", "Episode,Series,Movie,Season")
        .append_pair("fields", "MediaSources,Overview")
        .append_pair("enableUserData", "true");
    append_pagination(&mut request.url, Some(param.start_index), Some(param.limit))?;
    Ok(request)
}

pub(super) fn get_media_library_list(server: &EmbyServer) -> anyhow::Result<Request> {
    items_request(server, &["UserViews"], "get_media_library_list", "首页媒体库列表")
}

pub(super) fn get_media_library_child_latest(
    server: &EmbyServer, param: EmbyGetMediaLibraryChildLatestParam,
) -> anyhow::Result<Request> {
    let mut request = items_request(
        server, &["Items", "Latest"], "get_media_library_child_latest", "首页媒体库子项目最新几条",
    )?;
    if !param.parent_id.is_empty() {
        request.url.query_pairs_mut().append_pair("parentId", &param.parent_id);
    }
    request.url.query_pairs_mut().append_pair("enableUserData", "true");
    append_pagination(&mut request.url, None, Some(param.limit))?;
    Ok(request)
}

pub(super) fn get_media_library_child(
    server: &EmbyServer, param: EmbyGetMediaLibraryChildParam,
) -> anyhow::Result<Request> {
    let mut request = items_request(server, &["Items"], "get_media_library_child", "首页媒体库子项目")?;
    request.url.query_pairs_mut().append_pair("recursive", "true").append_pair("includeItemTypes", "Series,Movie");
    if !param.parent_id.is_empty() {
        request.url.query_pairs_mut().append_pair("parentId", &param.parent_id);
    }
    request.url.query_pairs_mut().append_pair("enableUserData", "true");
    append_pagination(&mut request.url, Some(param.start_index), Some(param.limit))?;
    Ok(request)
}

pub(super) fn count(server: &EmbyServer) -> anyhow::Result<Request> {
    user_request(server, Method::GET, &["Items", "Counts"], "count", "剧集数量统计")
}

pub(super) async fn items(
    server: &EmbyServer, item_id: &str, state: &tauri::State<'_, AppState>, use_cache: bool,
) -> anyhow::Result<String> {
    let cache_key = format!(
        "jellyfin:{}:{}:{}:{}",
        server.id.as_deref().unwrap_or_default(),
        server.user_id.as_deref().unwrap_or_default(),
        base_url(server)?,
        item_id
    );
    if use_cache {
        if let Some(cache) = state.emby_http_cache.read().await.get(&cache_key) {
            return Ok(cache.clone());
        }
    }
    let request = items_request(server, &["Items", item_id], "items", "item详情")?;
    let text = send_jellyfin_request(request, server, state).await?;
    state.emby_http_cache.write().await.insert(cache_key, text.clone());
    Ok(text)
}

pub(super) fn seasons(server: &EmbyServer, series_id: &str) -> anyhow::Result<Request> {
    let mut request = items_request(server, &["Shows", series_id, "Seasons"], "seasons", "剧下的季列表")?;
    request.url.query_pairs_mut().append_pair("fields", "Overview").append_pair("enableUserData", "true");
    Ok(request)
}

pub(super) fn episodes(server: &EmbyServer, param: EmbyEpisodesParam) -> anyhow::Result<Request> {
    let mut request = items_request(server, &["Shows", &param.series_id, "Episodes"], "episodes", "季下的集列表")?;
    if !param.season_id.is_empty() {
        request.url.query_pairs_mut().append_pair("seasonId", &param.season_id);
    }
    if let Some(start_item_id) = param.start_item_id.as_deref() {
        if !start_item_id.is_empty() {
            request.url.query_pairs_mut().append_pair("startItemId", start_item_id);
        }
    }
    request.url.query_pairs_mut().append_pair("enableUserData", "true");
    if param.extend_fields != Some(false) {
        request.url.query_pairs_mut().append_pair("fields", "MediaSources");
    }
    append_pagination(&mut request.url, param.start_index, param.limit)?;
    Ok(request)
}

fn playback_info_request(server: &EmbyServer, item_id: &str) -> anyhow::Result<Request> {
    let mut body = json!({
        "MaxStreamingBitrate": 1400000000,
        "EnableDirectPlay": true,
        "EnableDirectStream": true,
        "EnableTranscoding": false,
        "DeviceProfile": {
            "MaxStaticBitrate": 1400000000,
            "MusicStreamingTranscodingBitrate": 1920000,
            "DirectPlayProfiles": [{"Container": "", "Type": "Video"}, {"Container": "", "Type": "Audio"}]
        }
    });
    if let Some(user_id) = server.user_id.as_deref() {
        if !user_id.is_empty() {
            body["UserId"] = json!(user_id);
        }
    }
    let mut request = authenticated_request(
        server, Method::POST, &["Items", item_id, "PlaybackInfo"],
        "playback_info", "播放流媒体详情",
    )?;
    request.body = Some(body);
    Ok(request)
}

fn default_field(object: &mut Map<String, Value>, key: &str, default: Value) {
    match object.get(key) {
        None | Some(Value::Null) => {
            object.insert(key.to_string(), default);
        }
        _ => {}
    }
}

fn normalize_media_sources(value: Option<&mut Value>) {
    if let Some(Value::Array(sources)) = value {
        for source in sources {
            if let Value::Object(source) = source {
                for key in ["Id", "Name", "Container"] {
                    default_field(source, key, json!(""));
                }
                default_field(source, "MediaStreams", json!([]));
                if let Some(Value::String(url)) = source.get("DirectStreamUrl") {
                    if url.trim().is_empty() {
                        source.remove("DirectStreamUrl");
                    }
                }
            }
        }
    }
}

fn normalize_item(item: &mut Map<String, Value>) {
    default_field(item, "Name", json!(""));
    normalize_media_sources(item.get_mut("MediaSources"));
    if let Some(Value::Array(links)) = item.get_mut("ExternalUrls") {
        let mut valid_links = Vec::new();
        for mut link in links.drain(..) {
            let fields = match link.as_object_mut() {
                Some(fields) => fields,
                None => continue,
            };
            match fields.get("Url") {
                Some(Value::String(url)) if !url.is_empty() => {}
                _ => continue,
            }
            default_field(fields, "Name", json!(""));
            valid_links.push(link);
        }
        *links = valid_links;
    }
}

fn normalize_item_list(items: &mut [Value]) {
    for item in items {
        if let Value::Object(item) = item {
            normalize_item(item);
        }
    }
}

fn normalize_item_response(text: &str) -> anyhow::Result<String> {
    let mut value: Value = serde_json::from_str(text)?;
    match &mut value {
        Value::Object(item) => {
            if let Some(Value::Array(items)) = item.get_mut("Items") {
                normalize_item_list(items);
            } else {
                normalize_item(item);
            }
        }
        Value::Array(items) => normalize_item_list(items),
        _ => {}
    }
    Ok(serde_json::to_string(&value)?)
}

fn normalize_playback_info(text: &str) -> anyhow::Result<String> {
    // Jellyfin 允许省略这些字段；现有播放器仍读取原来的响应结构。
    let mut value: Value = serde_json::from_str(text)?;
    let info = match value.as_object_mut() {
        Some(info) => info,
        None => return Err(anyhow::anyhow!("无效的 Jellyfin 播放信息")),
    };
    default_field(info, "PlaySessionId", json!(""));
    default_field(info, "MediaSources", json!([]));
    normalize_media_sources(info.get_mut("MediaSources"));
    Ok(serde_json::to_string(&value)?)
}

pub(super) async fn playback_info(
    server: &EmbyServer, item_id: &str, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let request = playback_info_request(server, item_id)?;
    let text = send_jellyfin_request(request, server, state).await?;
    normalize_playback_info(&text)
}

pub(super) fn playback_report(
    server: &EmbyServer, action: Option<&str>, item_id: &str, media_source_id: &str, play_session_id: &str,
    position_ticks: u64,
) -> anyhow::Result<Request> {
    let mut path = vec!["Sessions", "Playing"];
    if let Some(action) = action {
        path.push(action);
    }
    let mut body = json!({"ItemId": item_id, "PositionTicks": i64::try_from(position_ticks)?});
    if !media_source_id.is_empty() {
        body["MediaSourceId"] = json!(media_source_id);
    }
    if !play_session_id.is_empty() {
        body["PlaySessionId"] = json!(play_session_id);
    }
    if action != Some("Stopped") {
        body["PlayMethod"] = json!("DirectStream");
    }
    let (log_method, log_label) = match action {
        None => ("playing", "开始播放"),
        Some("Progress") => ("playing_progress", "播放进度"),
        Some("Stopped") => ("playing_stopped", "播放停止"),
        Some(_) => ("playing", "开始播放"),
    };
    let mut request = authenticated_request(server, Method::POST, &path, log_method, log_label)?;
    request.body = Some(body);
    Ok(request)
}

pub(super) fn user_item_state(
    server: &EmbyServer, action: Method, collection: &str, item_id: &str,
    log_method: &'static str, log_label: &'static str,
) -> anyhow::Result<Request> {
    user_request(server, action, &[collection, item_id], log_method, log_label)
}

pub(super) fn get_direct_stream_url(server: &EmbyServer, stream_url: &str) -> anyhow::Result<String> {
    if let Ok(url) = Url::parse(stream_url) {
        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(anyhow::anyhow!("不支持的 Jellyfin 媒体 URL 协议"));
        }
        let url = url.to_string();
        tracing::debug!("拼接播放地址 {}", url);
        return Ok(url);
    }
    let mut base = http_url(base_url(server)?)?;
    if stream_url.starts_with("//") {
        let url = base.join(stream_url)?;
        let url = url.to_string();
        tracing::debug!("拼接播放地址 {}", url);
        return Ok(url);
    }
    let prefix = base.path().trim_end_matches('/');
    if let Some(rest) = stream_url.strip_prefix(prefix) {
        if rest.starts_with('/') {
            let url = base.join(stream_url)?;
            let url = url.to_string();
            tracing::debug!("拼接播放地址 {}", url);
            return Ok(url);
        }
    }
    {
        let mut path = match base.path_segments_mut() {
            Ok(path) => path,
            Err(_) => return Err(anyhow::anyhow!("无效的 Jellyfin 服务器地址")),
        };
        path.pop_if_empty();
        path.push("");
    }
    let url = base.join(stream_url.trim_start_matches('/'))?;
    let url = url.to_string();
    tracing::debug!("拼接播放地址 {}", url);
    Ok(url)
}

fn stream_endpoint(container: &str) -> String {
    if container.is_empty() {
        return "stream".to_string();
    }
    format!("stream.{container}")
}

pub(super) fn get_video_stream_url(server: &EmbyServer, param: EmbyGetVideoStreamUrlParam) -> anyhow::Result<String> {
    let mut url = endpoint(base_url(server)?, &["Videos", &param.item_id, &stream_endpoint(&param.container)])?;
    url.query_pairs_mut().append_pair("static", "true");
    if !param.media_source_id.is_empty() {
        url.query_pairs_mut().append_pair("mediaSourceId", &param.media_source_id);
    }
    if !param.play_session_id.is_empty() {
        url.query_pairs_mut().append_pair("playSessionId", &param.play_session_id);
    }
    let url = url.to_string();
    tracing::debug!("拼接视频地址 {}", url);
    Ok(url)
}

pub(super) fn get_audio_stream_url(server: &EmbyServer, param: EmbyGetAudioStreamUrlParam) -> anyhow::Result<String> {
    if !param.media_streams_is_external {
        return Err(anyhow::anyhow!("media_streams audio not external"));
    }
    let container = param.media_streams_codec.as_deref().unwrap_or_default();
    let mut url = endpoint(base_url(server)?, &["Audio", &param.item_id, &stream_endpoint(container)])?;
    url.query_pairs_mut()
        .append_pair("static", "true")
        .append_pair("audioStreamIndex", &i32::try_from(param.media_streams_index)?.to_string());
    if let Some(id) = param.media_source_id.as_deref() {
        if !id.is_empty() {
            url.query_pairs_mut().append_pair("mediaSourceId", id);
        }
    }
    if let Some(id) = param.play_session_id.as_deref() {
        if !id.is_empty() {
            url.query_pairs_mut().append_pair("playSessionId", id);
        }
    }
    let url = url.to_string();
    tracing::debug!("拼接音频地址 {}", url);
    Ok(url)
}

pub(super) fn get_subtitle_stream_url(
    server: &EmbyServer, param: EmbyGetSubtitleStreamUrlParam,
) -> anyhow::Result<String> {
    if !param.media_streams_is_external {
        return Err(anyhow::anyhow!("media_streams Subtitles not external"));
    }
    if let Some(url) = param.delivery_url.as_deref() {
        if !url.is_empty() {
            let url = get_direct_stream_url(server, url)?;
            tracing::debug!("拼接字幕地址 {}", url);
            return Ok(url);
        }
    }
    let source_id = if param.media_source_id.is_empty() { &param.item_id } else { &param.media_source_id };
    let format = match param.media_streams_codec.as_deref() {
        Some(codec) if !codec.is_empty() => codec,
        _ => "srt",
    };
    let url = endpoint(
        base_url(server)?,
        &[
            "Videos",
            &param.item_id,
            source_id,
            "Subtitles",
            &i32::try_from(param.media_streams_index)?.to_string(),
            &format!("Stream.{format}"),
        ],
    )?;
    let url = url.to_string();
    tracing::debug!("拼接字幕地址 {}", url);
    Ok(url)
}

pub(super) fn get_image_url(server: &EmbyServer, item_id: &str, image_type: &str) -> anyhow::Result<String> {
    let url = endpoint(base_url(server)?, &["Items", item_id, "Images", image_type])?;
    let url = url.to_string();
    tracing::debug!("拼接图片地址 {}", url);
    Ok(url)
}

#[cfg(test)]
mod tests;
