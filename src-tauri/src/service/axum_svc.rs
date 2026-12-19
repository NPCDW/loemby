use std::{collections::HashMap, net::SocketAddr, sync::Arc};

use axum::{Router, extract::{Path, Query, State}, http::HeaderValue, response::IntoResponse, routing::get};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use tokio::{fs::File, io::AsyncWriteExt, sync::RwLock};
use tokio_util::codec::{BytesCodec, FramedRead};
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;
use crate::{config::{app_state::{AppState, TauriNotify}, http_pool}, mapper::{emby_server_mapper, global_config_mapper, proxy_server_mapper, reverse_proxy_server_mapper}, service::{media_http_svc, player_svc, simkl_http_svc::{self, SimklHttpTokenParam}, trakt_http_svc::{self, TraktHttpTokenParam}}};

pub async fn init_axum_svc(axum_app_state: Arc<RwLock<Option<AxumAppState>>>, app_handle: tauri::AppHandle) -> anyhow::Result<()> {
    let addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let actual_port = listener.local_addr()?.port();
    tracing::info!("axum listening on {:?}", actual_port);
    
    *axum_app_state.write().await = Some(AxumAppState {
        app: app_handle,
        port: actual_port,
        playlist: Arc::new(RwLock::new(HashMap::new())),
        request: Arc::new(RwLock::new(HashMap::new())),
        play_media_redirect_cache: Arc::new(RwLock::new(HashMap::new())),
        trakt_auth_state: Arc::new(RwLock::new(vec![])),
        simkl_auth_state: Arc::new(RwLock::new(vec![])),
    });

    let router = Router::new()
        .route("/stream/{types}/{id}", get(stream))
        .route("/subtitle/{id}", get(subtitle))
        .route("/image/icon", get(image_icon))
        .route("/image/emby", get(image_emby))
        .route("/trakt_auth", get(trakt_auth))
        .route("/simkl_auth", get(simkl_auth))
        .route("/play_media/{id}/{media_source_select}", get(play_media))
        .with_state(axum_app_state);

    axum::serve(listener, router).await?;

    anyhow::Ok(())
}

async fn play_media(State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Path((id, media_source_select)): Path<(String, usize)>) -> axum::response::Response {
    tracing::debug!("play_media: {} {}", id, media_source_select);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    let cache_key = format!("{}-{}", id, media_source_select);
    if let Some(res) = axum_app_state.play_media_redirect_cache.read().await.clone().get(&cache_key) {
        return axum::response::Redirect::permanent(&res).into_response();
    }
    let res = player_svc::play_media(&axum_app_state, &id, media_source_select).await;
    if let Err(err) = res {
        tracing::error!("play_media: {} {} {:?}", id, media_source_select, err);
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("play_media: {} {} {:?}", id, media_source_select, err))
        ).into_response();
    }
    let res = res.unwrap();
    axum::response::Redirect::permanent(&res).into_response()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TraktAuthParam {
    pub code: String,
    pub state: String,
}

async fn trakt_auth(headers: axum::http::HeaderMap, State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Query(params): Query<TraktAuthParam>) -> axum::response::Response {
    tracing::debug!("trakt_auth: {:?} {:?}", params, headers);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    if !axum_app_state.trakt_auth_state.read().await.contains(&params.state) {
        tracing::error!("trakt_auth: {} 无效的 state", &params.state);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>trakt_auth: {} 无效的 state</body></html>", &params.state)).into_response();
    }
    let app_handle = axum_app_state.app;
    let redirect_uri = format!("http://127.0.0.1:{}/trakt_auth", axum_app_state.port);
    let res = trakt_http_svc::token(TraktHttpTokenParam {
        redirect_uri: redirect_uri.clone(),
        code: Some(params.code),
        refresh_token: None,
    }, &app_handle.state(), &app_handle).await;
    if let Err(err) = res {
        tracing::error!("trakt_auth: 根据code获取token失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>trakt_auth: 根据code获取token失败 {}</body></html>", err)).into_response();
    }
    let res = trakt_http_svc::save_access_token(res.unwrap(), redirect_uri, &app_handle.state()).await;
    if let Err(err) = res {
        tracing::error!("trakt_auth: 保存token失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>trakt_auth: 保存token失败 {}</body></html>", err)).into_response();
    }

    let res = app_handle.emit("trakt_auth", ());
    if let Err(err) = res {
        tracing::error!("trakt_auth: 向前台发送事件失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>trakt_auth: 向前台发送事件失败 {}</body></html>", err)).into_response();
    }
    let window = app_handle.webview_windows();
    let window = window.values().next().expect("Sorry, no window found");
    window.unminimize().expect("Sorry, no window unminimize");
    window.show().expect("Sorry, no window show");
    window.set_focus().expect("Can't Bring Window to Focus");
    axum::response::Html("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>授权成功，您可以关闭网页，并返回应用了</body></html>").into_response()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SimklAuthParam {
    pub code: String,
    pub state: String,
}

async fn simkl_auth(headers: axum::http::HeaderMap, State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Query(params): Query<SimklAuthParam>) -> axum::response::Response {
    tracing::debug!("simkl_auth: {:?} {:?}", params, headers);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    if !axum_app_state.simkl_auth_state.read().await.contains(&params.state) {
        tracing::error!("simkl_auth: {} 无效的 state", &params.state);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>simkl_auth: {} 无效的 state</body></html>", &params.state)).into_response();
    }
    let app_handle = axum_app_state.app;
    let redirect_uri = format!("http://127.0.0.1:{}/simkl_auth", axum_app_state.port);
    let res = simkl_http_svc::token(SimklHttpTokenParam {
        redirect_uri: redirect_uri.clone(),
        code: params.code,
    }, &app_handle.state(), &app_handle).await;
    if let Err(err) = res {
        tracing::error!("simkl_auth: 根据code获取token失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>simkl_auth: 根据code获取token失败 {}</body></html>", err)).into_response();
    }
    let res = simkl_http_svc::save_access_token(res.unwrap(), &app_handle.state()).await;
    if let Err(err) = res {
        tracing::error!("simkl_auth: 保存token失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>simkl_auth: 保存token失败 {}</body></html>", err)).into_response();
    }

    let res = app_handle.emit("simkl_auth", ());
    if let Err(err) = res {
        tracing::error!("simkl_auth: 向前台发送事件失败 {}", err);
        return axum::response::Html(format!("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>simkl_auth: 向前台发送事件失败 {}</body></html>", err)).into_response();
    }
    let window = app_handle.webview_windows();
    let window = window.values().next().expect("Sorry, no window found");
    window.unminimize().expect("Sorry, no window unminimize");
    window.show().expect("Sorry, no window show");
    window.set_focus().expect("Can't Bring Window to Focus");
    axum::response::Html("<html><body style='background-color: #1D1E1F; color: #FFFFFF'>授权成功，您可以关闭网页，并返回应用了</body></html>").into_response()
}

/// 逐跳首部（hop-by-hop），只描述当前这一条 TCP 连接的语义，代理不能原样转发，
/// 否则上游的 connection: close / transfer-encoding: chunked 会被透传给播放器（或反向透传给上游），
/// mpv 会认为这条连接已经不能复用，于是每个 ts 都重新建连
const HOP_BY_HOP_HEADERS: [axum::http::HeaderName; 9] = [
    axum::http::header::CONNECTION,
    axum::http::HeaderName::from_static("keep-alive"),
    axum::http::HeaderName::from_static("proxy-connection"),
    axum::http::header::TRANSFER_ENCODING,
    axum::http::header::UPGRADE,
    axum::http::header::TE,
    axum::http::header::TRAILER,
    axum::http::header::PROXY_AUTHENTICATE,
    axum::http::header::PROXY_AUTHORIZATION,
];

fn remove_hop_by_hop_headers(headers: &mut axum::http::HeaderMap) {
    for name in HOP_BY_HOP_HEADERS.iter() {
        headers.remove(name);
    }
}

async fn stream(headers: axum::http::HeaderMap, State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Path((types, id)): Path<(String, String)>) -> axum::response::Response {
    tracing::debug!("stream: {} {} {:?}", types, id, headers);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    let request = axum_app_state.request.read().await.clone();
    let request = match request.get(&id).clone() {
        Some(request) => request,
        None => {
            tracing::error!("没有找到 {} 对应的流媒体", &id);
            return (
                axum::http::StatusCode::NOT_FOUND,
                axum::http::HeaderMap::new(),
                axum::body::Body::new("没有找到对应的流媒体".to_string())
            ).into_response();
        }
    };

    let app_state = axum_app_state.app.state::<AppState>().clone();
    let emby_server = match emby_server_mapper::get_cache(&request.emby_server_id, &app_state).await {
        Some(emby_server) => emby_server,
        None => return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new("emby_server 不存在".to_string())
        ).into_response(),
    };
    let proxy_url = proxy_server_mapper::get_play_proxy_url(emby_server.play_proxy_id.clone(), &app_state).await;
    let client = http_pool::get_stream_http_client(proxy_url, &app_state).await.unwrap();
    let mut request_headers = media_http_svc::authorization_headers(&emby_server);
    if let Some(range) = headers.get(axum::http::header::RANGE) {
        request_headers.insert(axum::http::header::RANGE, range.clone());
    }
    request_headers.insert("icy-metadata", HeaderValue::from_str("1").unwrap());
    request_headers.insert(axum::http::header::ACCEPT, HeaderValue::from_str("*/*").unwrap());
    request_headers.insert(axum::http::header::ACCEPT_ENCODING, HeaderValue::from_str("deflate, gzip, br, zstd").unwrap());
    let mut url = request.stream_url.clone();
    // 若配置了反代服务器，链接指向原始地址时需要拼接反代服务器前缀
    let reverse_proxy_url = reverse_proxy_server_mapper::get_reverse_proxy_url(emby_server.reverse_proxy_id.clone(), &app_state).await;
    url = reverse_proxy_server_mapper::apply_reverse_proxy_url(&url, reverse_proxy_url.as_deref());
    // 处理错误和手动重定向
    let mut redirect_count = 0u8;
    let response = loop {
        if redirect_count > 10 {
            tracing::error!("stream: {} {} {:?} 重定向次数过多", types, &id, emby_server.user_agent);
            axum_app_state.app.emit("tauri_notify", TauriNotify {
                event_type: "ElMessage".to_string(),
                message_type: "error".to_string(),
                title: None,
                message: format!("媒体流重定向次数过多"),
            }).unwrap();
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                axum::http::HeaderMap::new(),
                axum::body::Body::new("重定向次数过多".to_string())
            ).into_response();
        }
        let res = client
            .get(url)
            .headers(request_headers.clone())
            .send()
            .await;
        tracing::debug!("stream: {} {} {:?} {:?} 重定向次数 {} 媒体流响应 {:?}", types, &id, request, request_headers, redirect_count, res);
        match res {
            Err(err) => {
                tracing::error!("stream: {} {} {:?} 媒体流响应 {:?}", types, &id, emby_server.user_agent, err);
                axum_app_state.app.emit("tauri_notify", TauriNotify {
                    event_type: "ElMessage".to_string(),
                    message_type: "error".to_string(),
                    title: None,
                    message: format!("媒体流响应错误: {}", err),
                }).unwrap();
                return (
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    axum::http::HeaderMap::new(),
                    axum::body::Body::new(err.to_string())
                ).into_response();
            },
            Ok(response) => {
                if !response.status().is_redirection() {
                    break response;
                }
                tracing::debug!("stream: {} {} 手动重定向", types, &id);
                match response.headers().get(axum::http::header::LOCATION) {
                    None => {
                        tracing::error!("stream: {} {} {:?} 手动重定向失败，媒体流响应没有 Location 头", types, &id, request);
                        axum_app_state.app.emit("tauri_notify", TauriNotify {
                            event_type: "ElMessage".to_string(),
                            message_type: "error".to_string(),
                            title: None,
                            message: format!("手动重定向失败，媒体流响应没有 Location 头"),
                        }).unwrap();
                        return (
                            axum::http::StatusCode::SERVICE_UNAVAILABLE,
                            axum::http::HeaderMap::new(),
                            axum::body::Body::new("手动重定向失败，媒体流响应没有 Location 头".to_string())
                        ).into_response();
                    },
                    Some(location) => {
                        tracing::debug!("stream: {} {} {:?} 手动重定向到 {:?}", types, &id, request, location);
                        // /cdn?path=/mnt/files/nfs-files/resources\xe7\x94\xb5\xe8\xa7\x86\xe5\x89\xa7/\xe6\xac\xa7\xe7\xbe\x8e\xe5\x89\xa7/\xe6\x98\xaf\xef\xbc\x8c\xe9\xa6\x96\xe7\x9b\xb8 (1986)/Season 1/\xe6\x98\xaf\xef\xbc\x8c\xe9\xa6\x96\xe7\x9b\xb8 - S01E04 - \xe7\xac\xac 4 \xe9\x9b\x86.mp4
                        // 如果使用 location.to_str() 这个方法会报错，所以可能是因为这个原因所以没有自动重定向
                        url = String::from_utf8_lossy(location.as_bytes()).to_string();
                        redirect_count += 1;
                    },
                }
            },
        }
    };
    let mut response_headers = response.headers().clone();
    // 上游响应头中的逐跳首部不能透传给播放器：
    // 1. connection: close 会让 mpv 认为这条连接不能复用，下一个 ts 又去新建连接
    // 2. transfer-encoding 需要交给 hyper 依据实际的 body 重新生成，否则会出现二次分块
    remove_hop_by_hop_headers(&mut response_headers);
    if !response.status().is_success() {
        let status = response.status();
        tracing::error!("stream: {} {} {:?} 媒体流响应 {:?} {:?}", types, &id, request_headers, status, headers);
        let mut stream = response.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(Ok(chunk)) = stream.next().await {
            bytes.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&bytes);
        tracing::error!("stream: {} {} {:?} 错误响应内容: {}", types, &id, request_headers, text);
        axum_app_state.app.emit("tauri_notify", TauriNotify {
            event_type: "ElMessage".to_string(),
            message_type: "error".to_string(),
            title: None,
            message: format!("媒体流响应错误: {} {} {}", status.as_u16(), status.canonical_reason().unwrap_or("Unknown"), text),
        }).unwrap();
        return (
            status,
            response_headers,
        ).into_response();
    }
    // 内容类型可能包含编码，如: Content-Type: application/vnd.apple.mpegurl; charset=utf-8
    let response_content_type = if let Some(content_type) = response_headers.get(axum::http::header::CONTENT_TYPE) {
        content_type.to_str().unwrap_or("").trim()
    } else { "" };
    if response_content_type.starts_with("application/vnd.apple.mpegurl") || response_content_type.starts_with("application/x-mpegurl")
        || response_content_type.starts_with("application/mpegurl") || response_content_type.starts_with("audio/mpegurl") {
        let status = response.status();
        // 相对路径分片要以播放列表的实际地址为基准解析，手动重定向后的最终地址才是它的真实位置
        let base_url = match url::Url::parse(response.url().as_str().trim_prefix(&reverse_proxy_url.unwrap_or("".to_string()))) {
            Ok(url) => url,
            Err(_) => {
                tracing::error!("stream: {} {} {:?} 媒体流响应 base_url 解析错误: {}", types, &id, request_headers, response.url());
                axum_app_state.app.emit("tauri_notify", TauriNotify {
                    event_type: "ElMessage".to_string(),
                    message_type: "error".to_string(),
                    title: None,
                    message: format!("媒体流响应 base_url 解析错误: {} {} {}", status.as_u16(), status.canonical_reason().unwrap_or("Unknown"), response.url()),
                }).unwrap();
                return (status, response_headers).into_response();
            },
        };
        // 不能复用上游响应头：m3u8 内容被改写后长度与上游 content-length 不一致，没有这个头，出现了 transfer-encoding: chunked 这个头也有问题，
        // hyper 在 debug 构建下会直接 assert panic（连接被关闭，客户端收到空响应）。
        // 这里只保留 content-type，其余由 axum/hyper 重新生成。
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(axum::http::header::CONTENT_TYPE, response_headers.get(axum::http::header::CONTENT_TYPE).unwrap().clone());
        tracing::debug!("stream: {} {} 响应为 m3u8 文件", types, &id);
        let mut stream = response.bytes_stream();
        let mut bytes = Vec::new();
        while let Some(Ok(chunk)) = stream.next().await {
            bytes.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&bytes);
        tracing::debug!("stream: {} {} m3u8 文件下载完成，开始解析链接", types, &id);
        // 将 m3u8 文件中的链接替换为本地链接
        let mut res_lines = Vec::new();
        let re = regex::Regex::new(r#"https?://[^\s<>\"']+"#).unwrap();
        let mut request_guard = axum_app_state.request.write().await;
        for line in text.lines() {
            let mut res = line.to_string();
            for mat in re.find_iter(line) {
                let link = mat.as_str();
                let uuid = uuid::Uuid::new_v4().to_string();
                request_guard.insert(uuid.clone(), AxumAppStateEmbyStreamRequest {
                    stream_url: link.to_string(),
                    emby_server_id: emby_server.id.clone().unwrap(),
                });
                let local_url = format!("http://127.0.0.1:{}/stream/m3u8/{}", axum_app_state.port, uuid);
                res = res.replace(link, &local_url);
            }
            // 非标签行且未被替换为本地链接时，是相对路径分片（video0.jpeg、../seg.ts、/seg.ts 等），
            // 以播放列表地址为基准解析成完整 http 链接，再交给本地代理
            if !res.is_empty() && !res.starts_with("#") && !res.starts_with("http:") && !res.starts_with("https:") {
                let link = base_url.join(res.trim())
                    .map(|url| url.to_string())
                    .unwrap_or_else(|_| res.trim().to_string());
                let uuid = uuid::Uuid::new_v4().to_string();
                request_guard.insert(uuid.clone(), AxumAppStateEmbyStreamRequest {
                    // 播放列表本身可能已通过反代访问，避免重复拼接反代前缀
                    stream_url: link,
                    emby_server_id: emby_server.id.clone().unwrap(),
                });
                res = format!("http://127.0.0.1:{}/stream/m3u8/{}", axum_app_state.port, uuid);
            }
            res_lines.push(res);
        }
        drop(request_guard);
        tracing::debug!("stream: {} {} m3u8 文件链接替换完成", types, &id);
        return (
            status,
            headers,
            axum::body::Body::new(res_lines.join("\n"))
        ).into_response();
    }
    (
        response.status(),
        response_headers,
        axum::body::Body::from_stream(response.bytes_stream())
    ).into_response()
}

async fn subtitle(headers: axum::http::HeaderMap, State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Path(id): Path<String>) -> axum::response::Response {
    tracing::debug!("subtitle: {} {:?}", id, headers);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    let request = axum_app_state.request.read().await;
    let request = match request.get(&id).clone() {
        Some(request) => request,
        None => {
            tracing::error!("没有找到 {} 对应的流媒体", &id);
            return (
                axum::http::StatusCode::NOT_FOUND,
                axum::http::HeaderMap::new(),
                axum::body::Body::new("没有找到对应的流媒体".to_string())
            ).into_response();
        }
    };
    let app_state = axum_app_state.app.state::<AppState>().clone();
    let emby_server = match emby_server_mapper::get_cache(&request.emby_server_id, &app_state).await {
        Some(emby_server) => emby_server,
        None => return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new("emby_server 不存在".to_string())
        ).into_response(),
    };

    let mut url = request.stream_url.clone();
    let cache_digest = sha256::digest(&url);
    let cache_file_path = axum_app_state.app.path().resolve(&format!("cache/subtitle/{}.ass", cache_digest), tauri::path::BaseDirectory::AppLocalData).unwrap();
    if cache_file_path.exists() {
        tracing::debug!("subtitle: {:?} {} 从缓存读取", cache_file_path, id);
        let file = match tokio::fs::File::open(&cache_file_path).await {
            Ok(file) => file,
            Err(err) => return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::http::HeaderMap::new(),
                axum::body::Body::new(format!("从缓存读取失败 {}", err))
            ).into_response(),
        };

        return (
            axum::http::StatusCode::OK,
            axum::http::HeaderMap::new(),
            axum::body::Body::from_stream(FramedRead::new(file, BytesCodec::new()))
        ).into_response();
    }

    // 若配置了反代服务器，链接指向原始地址时需要拼接反代服务器前缀
    url = reverse_proxy_server_mapper::resolve_reverse_url(&url, emby_server.reverse_proxy_id.clone(), &app_state).await;
    let proxy_url = proxy_server_mapper::get_play_proxy_url(emby_server.play_proxy_id.clone(), &app_state).await;
    let client = match http_pool::get_image_http_client(proxy_url, &app_state).await {
        Ok(client) => client,
        Err(err) => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("http连接池获取失败 {}", err))
        ).into_response(),
    };
    let request_headers = media_http_svc::authorization_headers(&emby_server);
    let res = client
        .get(url)
        .headers(request_headers.clone())
        .send()
        .await;
    tracing::debug!("subtitle: {:?} 媒体流响应 {:?}", id, res);
    if let Err(err) = res {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(err.to_string())
        ).into_response()
    }
    let response = res.unwrap();
    let mut response_headers = response.headers().clone();
    remove_hop_by_hop_headers(&mut response_headers);
    (
        response.status(),
        response_headers,
        axum::body::Body::from_stream(response.bytes_stream())
    ).into_response()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmbyImageParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub image_type: String,
    pub request_scope: Option<String>,
}

async fn image_emby(State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Query(param): Query<EmbyImageParam>) -> axum::response::Response {
    tracing::debug!("image: {:?}", param);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    let state = axum_app_state.app.state::<AppState>().clone();
    let emby_server = match emby_server_mapper::get_cache(&param.emby_server_id, &state).await {
        Some(emby_server) => emby_server,
        None => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("emby_server not found"))
        ).into_response(),
    };
    let proxy_url = proxy_server_mapper::get_browse_proxy_url(emby_server.browse_proxy_id.clone(), &state).await;
    let image_url = match media_http_svc::get_image_url(&param.emby_server_id, &param.item_id, &param.image_type, &state).await {
        Ok(url) => url,
        Err(_) => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("image url error"))
        ).into_response(),
    };
    let cache_key = sha256::digest(&image_url);
    let cache_key = format!("image/{}/{}/{}.png", param.emby_server_id, param.image_type, cache_key);
    let image_url = reverse_proxy_server_mapper::resolve_reverse_url(&image_url, emby_server.reverse_proxy_id.clone(), &state).await;
    let request_name = format!(
        "emby image server={} item={} type={}",
        param.emby_server_id, param.item_id, param.image_type,
    );
    
    image(axum_app_state, ImageParam { proxy_url, image_url, cache_key, request_name, request_scope: param.request_scope }, Some(&emby_server)).await
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IconImageParam {
    pub image_url: String,
}

async fn image_icon(State(axum_app_state): State<Arc<RwLock<Option<AxumAppState>>>>, Query(param): Query<IconImageParam>) -> axum::response::Response {
    tracing::debug!("image: {:?}", param);
    let axum_app_state = axum_app_state.read().await.clone().unwrap();
    let state = axum_app_state.app.state::<AppState>().clone();
    let app_proxy_id = global_config_mapper::get_cache("app_proxy_id", &state).await;
    let proxy_url = proxy_server_mapper::get_app_proxy_url(app_proxy_id, &state).await;
    let app_reverse_proxy_id = global_config_mapper::get_cache("app_reverse_proxy_id", &state).await;
    let cache_key = sha256::digest(&param.image_url);
    let cache_key = format!("icon/{}.png", cache_key);
    let image_url = reverse_proxy_server_mapper::resolve_reverse_url(&param.image_url, app_reverse_proxy_id, &state).await;

    image(axum_app_state, ImageParam { proxy_url, image_url, cache_key, request_name: "icon image".to_string(), request_scope: None }, None).await
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImageParam {
    pub proxy_url: Option<String>,
    pub image_url: String,
    pub cache_key: String,
    pub request_name: String,
    pub request_scope: Option<String>,
}

async fn image(axum_app_state: AxumAppState, param: ImageParam, emby_server: Option<&emby_server_mapper::EmbyServer>) -> axum::response::Response {
    let app_state = axum_app_state.app.state::<AppState>().clone();
    let cancellation = if let Some(request_scope) = param.request_scope.as_deref() {
        match http_pool::get_page_request_cancellation(request_scope, &app_state).await {
            Some(cancellation) => Some(cancellation),
            None => {
                tracing::debug!(request = %param.request_name, scope = %request_scope, "图片请求已取消，页面作用域已结束");
                return (
                    axum::http::StatusCode::GONE,
                    axum::http::HeaderMap::new(),
                    axum::body::Body::new("page request scope has ended".to_string()),
                ).into_response();
            }
        }
    } else {
        None
    };
    image_inner(axum_app_state, param, emby_server, cancellation).await
}

async fn image_inner(
    axum_app_state: AxumAppState,
    param: ImageParam,
    emby_server: Option<&emby_server_mapper::EmbyServer>,
    cancellation: Option<tokio_util::sync::CancellationToken>,
) -> axum::response::Response {
    tracing::debug!("image: {:?}", param);
    let state = axum_app_state.app.state::<AppState>().clone();
    let disabled_image_cache = global_config_mapper::get_cache("disabled_image_cache", &state).await.unwrap_or("off".to_string()) == "on";

    let cache_file_path = axum_app_state.app.path().resolve(&format!("cache/{}", param.cache_key), tauri::path::BaseDirectory::AppLocalData).unwrap();
    if cache_file_path.exists() && !disabled_image_cache {
        tracing::debug!("image: {:?} {:?} 从缓存读取", cache_file_path, param);
        let file = match tokio::fs::File::open(&cache_file_path).await {
            Ok(file) => file,
            Err(err) => return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::http::HeaderMap::new(),
                axum::body::Body::new(format!("从缓存读取失败 {}", err))
            ).into_response(),
        };

        return (
            axum::http::StatusCode::OK,
            axum::body::Body::from_stream(FramedRead::new(file, BytesCodec::new()))
        ).into_response();
    }

    let app_state = axum_app_state.app.state::<AppState>().clone();
    let client = match http_pool::get_image_http_client(param.proxy_url.clone(), &app_state).await {
        Ok(client) => client,
        Err(err) => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("http连接池获取失败 {}", err))
        ).into_response(),
    };
    let request_headers = if let Some(emby_server) = emby_server {
        media_http_svc::authorization_headers(emby_server)
    } else {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(axum::http::header::USER_AGENT, HeaderValue::from_static(concat!("loemby/", env!("CARGO_PKG_VERSION"))));
        headers
    };
    let request = client
        .get(param.image_url.clone())
        .headers(request_headers.clone())
        .send();
    let res = if let Some(cancellation) = cancellation.as_ref() {
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => {
                tracing::debug!(request = %param.request_name, scope = %param.request_scope.as_deref().unwrap_or_default(), "图片请求已取消");
                return (
                    axum::http::StatusCode::GONE,
                    axum::http::HeaderMap::new(),
                    axum::body::Body::new("page request canceled".to_string()),
                ).into_response();
            }
            result = request => result,
        }
    } else {
        request.await
    };
    tracing::debug!("image: {:?} {:?} 媒体流响应 {:?}", param, request_headers, res);
    if let Err(err) = res {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(err.to_string())
        ).into_response()
    }
    let response = res.unwrap();
    let status = response.status();
    let mut response_headers = response.headers().clone();
    remove_hop_by_hop_headers(&mut response_headers);
    let mut stream = response.bytes_stream();
    if disabled_image_cache {
        if let Some(cancellation) = cancellation {
            let (sender, receiver) = tokio::sync::mpsc::channel(4);
            let request_name = param.request_name.clone();
            let request_scope = param.request_scope.clone().unwrap_or_default();
            tokio::spawn(async move {
                loop {
                    let next_chunk = tokio::select! {
                        biased;
                        _ = cancellation.cancelled() => {
                            tracing::debug!(request = %request_name, scope = %request_scope, "图片请求已取消");
                            break;
                        },
                        chunk = stream.next() => chunk,
                    };
                    let Some(chunk) = next_chunk else {
                        break;
                    };
                    if sender.send(chunk).await.is_err() {
                        tracing::debug!(request = %request_name, scope = %request_scope, "图片响应连接已关闭，停止上游读取");
                        break;
                    }
                }
            });
            return (
                status,
                response_headers,
                axum::body::Body::from_stream(ReceiverStream::new(receiver))
            ).into_response();
        }
        return (
            status,
            response_headers,
            axum::body::Body::from_stream(stream)
        ).into_response();
    }
    if !cache_file_path.parent().unwrap().exists() {
        std::fs::create_dir_all(cache_file_path.parent().unwrap()).unwrap();
    }
    let temp_cache_file_path = cache_file_path.with_file_name(format!(
        "{}.{}.part",
        cache_file_path.file_name().unwrap().to_string_lossy(),
        uuid::Uuid::new_v4(),
    ));
    let mut cache_file = match File::create(&temp_cache_file_path).await {
        Ok(file) => file,
        Err(err) => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("创建图片缓存失败 {}", err)),
        ).into_response(),
    };
    loop {
        let next_chunk = if let Some(cancellation) = cancellation.as_ref() {
            tokio::select! {
                biased;
                _ = cancellation.cancelled() => {
                    tracing::debug!(request = %param.request_name, scope = %param.request_scope.as_deref().unwrap_or_default(), "图片请求已取消");
                    drop(cache_file);
                    let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
                    return (
                        axum::http::StatusCode::GONE,
                        axum::http::HeaderMap::new(),
                        axum::body::Body::new("page request canceled".to_string()),
                    ).into_response();
                }
                chunk = stream.next() => chunk,
            }
        } else {
            stream.next().await
        };
        match next_chunk {
            Some(Ok(chunk)) => {
                if let Err(err) = cache_file.write_all(&chunk).await {
                    drop(cache_file);
                    let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
                    return (
                        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                        axum::http::HeaderMap::new(),
                        axum::body::Body::new(format!("写入图片缓存失败 {}", err)),
                    ).into_response();
                }
            }
            Some(Err(err)) => {
                drop(cache_file);
                let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
                return (
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    axum::http::HeaderMap::new(),
                    axum::body::Body::new(err.to_string()),
                ).into_response();
            }
            None => break,
        }
    }
    if let Err(err) = cache_file.flush().await {
        drop(cache_file);
        let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
        return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("刷新图片缓存失败 {}", err)),
        ).into_response();
    }
    drop(cache_file);
    if cancellation.as_ref().is_some_and(tokio_util::sync::CancellationToken::is_cancelled) {
        tracing::debug!(request = %param.request_name, scope = %param.request_scope.as_deref().unwrap_or_default(), "图片请求已取消");
        let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
        return (
            axum::http::StatusCode::GONE,
            axum::http::HeaderMap::new(),
            axum::body::Body::new("page request canceled".to_string()),
        ).into_response();
    }
    if let Err(err) = tokio::fs::rename(&temp_cache_file_path, &cache_file_path).await {
        let cache_already_exists = cache_file_path.exists();
        let _ = tokio::fs::remove_file(&temp_cache_file_path).await;
        if !cache_already_exists {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::http::HeaderMap::new(),
                axum::body::Body::new(format!("保存图片缓存失败 {}", err)),
            ).into_response();
        }
    }

    let file = match tokio::fs::File::open(&cache_file_path).await {
        Ok(file) => file,
        Err(err) => return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::http::HeaderMap::new(),
            axum::body::Body::new(format!("从缓存读取失败 {}", err))
        ).into_response(),
    };
    (
        status,
        response_headers,
        axum::body::Body::from_stream(FramedRead::new(file, BytesCodec::new()))
    ).into_response()
}

#[derive(Clone, Debug)]
pub struct MediaPlaylistParam {
    pub playlist_index: usize,
    pub playlist_total: usize,
    pub emby_server_id: String,
    pub series_id: Option<String>,
    pub series_name: String,
    pub item_id: String,
    pub item_name: String,
    pub playback_position_ticks: u64,
    pub use_direct_link: bool,
    pub select_policy: String,
    pub version_select: usize,
    pub video_select: i32,
    pub audio_select: i32,
    pub subtitle_select: i32,
    pub mpv_ipc: String,
    pub media_title: String,
    pub download: bool,
}

#[derive(Clone, Debug)]
pub struct AxumAppStateEmbyStreamRequest {
    pub stream_url: String,
    pub emby_server_id: String,
}

#[derive(Clone)]
pub struct AxumAppState {
    pub app: tauri::AppHandle,
    pub port: u16,
    pub playlist: Arc::<RwLock<HashMap<String, MediaPlaylistParam>>>,
    pub request: Arc::<RwLock<HashMap<String, AxumAppStateEmbyStreamRequest>>>,
    pub play_media_redirect_cache: Arc::<RwLock<HashMap<String, String>>>,
    pub trakt_auth_state: Arc::<RwLock<Vec<String>>>,
    pub simkl_auth_state: Arc::<RwLock<Vec<String>>>,
}
