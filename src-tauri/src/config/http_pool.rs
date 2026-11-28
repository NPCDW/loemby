use crate::mapper::global_config_mapper;

use super::app_state::AppState;
use reqwest_middleware::ClientBuilder;
use reqwest_retry::{RetryTransientMiddleware, policies::ExponentialBackoff};

pub async fn get_api_http_client(proxy_url: Option<String>, state: &tauri::State<'_, AppState>) -> anyhow::Result<reqwest_middleware::ClientWithMiddleware> {
    api_http_client(proxy_url, false, state).await
}

pub async fn get_emby_api_http_client(proxy_url: Option<String>, state: &tauri::State<'_, AppState>) -> anyhow::Result<reqwest_middleware::ClientWithMiddleware> {
    api_http_client(proxy_url, true, state).await
}

fn wrapped_upstream_origin(url: &url::Url) -> Option<url::Origin> {
    let path = url.path();
    let index = ["/http://", "/https://"].into_iter().filter_map(|prefix| path.find(prefix)).min()?;
    Some(url::Url::parse(&path[index + 1..]).ok()?.origin())
}

fn emby_api_redirect(attempt: reqwest::redirect::Attempt<'_>) -> reqwest::redirect::Action {
    if attempt.previous().len() >= 10 {
        return attempt.error("too many redirects");
    }
    let next = attempt.url();
    if attempt.previous().last().is_some_and(|previous| {
        previous.origin() != next.origin() || wrapped_upstream_origin(previous) != wrapped_upstream_origin(next)
    }) {
        // reqwest 不会自动移除跨源重定向中的 X-Emby-Token。
        return attempt.stop();
    }
    attempt.follow()
}

async fn api_http_client(proxy_url: Option<String>, emby: bool, state: &tauri::State<'_, AppState>) -> anyhow::Result<reqwest_middleware::ClientWithMiddleware> {
    let mut proxy_key = proxy_url.clone().unwrap_or("no".to_string());
    if emby {
        proxy_key.insert_str(0, "emby:");
    }
    let danger_accept_invalid_certs = global_config_mapper::get_cache("danger_accept_invalid_certs", state).await;
    // 必须 clone 否则在 read 未完成时 write 会锁住
    let reqwest_pool = state.api_reqwest_pool.read().await.clone();
    let client = reqwest_pool.get(&proxy_key);
    let client = if client.is_some() {
        client.unwrap().to_owned()
    } else {
        let mut client = reqwest::Client::builder()
            .danger_accept_invalid_certs(Some("true".to_string()) == danger_accept_invalid_certs)
            .pool_max_idle_per_host(6)
            .pool_idle_timeout(tokio::time::Duration::from_secs(90))
            .read_timeout(tokio::time::Duration::from_secs(30))
            .connect_timeout(tokio::time::Duration::from_secs(30));
        if emby {
            client = client.redirect(reqwest::redirect::Policy::custom(emby_api_redirect));
        }
        if let Some(proxy_url) = proxy_url {
            let proxy = reqwest::Proxy::all(&proxy_url);
            if proxy.is_err() {
                return Err(anyhow::anyhow!("{} 代理不正确 {:?}", proxy_url, proxy));
            }
            client = client.proxy(proxy.unwrap());
        }
        let client = client.build()?;
        let retry_policy = ExponentialBackoff::builder().build_with_max_retries(3);
        let client = ClientBuilder::new(client)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .build();
        state.api_reqwest_pool.write().await.insert(proxy_key, client.clone());
        client
    };
    anyhow::Ok(client)
}

pub async fn get_image_http_client(proxy_url: Option<String>, state: &tauri::State<'_, AppState>) -> anyhow::Result<reqwest_middleware::ClientWithMiddleware> {
    let proxy_key = proxy_url.clone().unwrap_or("no".to_string());
    let danger_accept_invalid_certs = global_config_mapper::get_cache("danger_accept_invalid_certs", state).await;
    // 必须 clone 否则在 read 未完成时 write 会锁住
    let reqwest_pool = state.image_reqwest_pool.read().await.clone();
    let client = reqwest_pool.get(&proxy_key);
    let client = if client.is_some() {
        client.unwrap().to_owned()
    } else {
        let mut client = reqwest::Client::builder()
            .danger_accept_invalid_certs(Some("true".to_string()) == danger_accept_invalid_certs)
            .pool_max_idle_per_host(6)
            .pool_idle_timeout(tokio::time::Duration::from_secs(90))
            .read_timeout(tokio::time::Duration::from_secs(30))
            .connect_timeout(tokio::time::Duration::from_secs(30));
        if let Some(proxy_url) = proxy_url {
            let proxy = reqwest::Proxy::all(&proxy_url);
            if proxy.is_err() {
                return Err(anyhow::anyhow!("{} 代理不正确 {:?}", proxy_url, proxy));
            }
            client = client.proxy(proxy.unwrap());
        }
        let client = client.build()?;
        let retry_policy = ExponentialBackoff::builder().build_with_max_retries(3);
        let client = ClientBuilder::new(client)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .build();
        state.image_reqwest_pool.write().await.insert(proxy_key, client.clone());
        client
    };
    anyhow::Ok(client)
}

pub async fn get_stream_http_client(proxy_url: Option<String>, state: &tauri::State<'_, AppState>) -> anyhow::Result<reqwest_middleware::ClientWithMiddleware> {
    let proxy_key = proxy_url.clone().unwrap_or("no".to_string());
    let danger_accept_invalid_certs = global_config_mapper::get_cache("danger_accept_invalid_certs", state).await;
    // 必须 clone 否则在 read 未完成时 write 会锁住
    let reqwest_pool = state.stream_reqwest_pool.read().await.clone();
    let client = reqwest_pool.get(&proxy_key);
    let client = if client.is_some() {
        client.unwrap().to_owned()
    } else {
        let mut client = reqwest::Client::builder()
            .danger_accept_invalid_certs(Some("true".to_string()) == danger_accept_invalid_certs)
            // 禁用自动重定向，因为重定向到的网址可能有不规范的编码，或者重定向后 reqwest 默认只会携带 ua 和 auth ,不会携带 x-emby-token 导致无法访问
            .redirect(reqwest::redirect::Policy::none())
            // 流媒体必须复用连接：m3u8 里的每个 ts 都是一次独立的请求，如果每次请求都新建一个 Client
            // （连接池也随 Client 一起被销毁），那么每个 ts 都会重新握手建连，表现为每个切片一条连接
            .pool_max_idle_per_host(6)
            .pool_idle_timeout(tokio::time::Duration::from_secs(90))
            // 注意：流媒体不能设置 read_timeout，播放器可能长时间挂着连接不读取数据
            .connect_timeout(tokio::time::Duration::from_secs(30));
        if let Some(proxy_url) = proxy_url {
            let proxy = reqwest::Proxy::all(&proxy_url);
            if proxy.is_err() {
                return Err(anyhow::anyhow!("{} 代理不正确 {:?}", proxy_url, proxy));
            }
            client = client.proxy(proxy.unwrap());
        }
        let client = client.build()?;
        let retry_policy = ExponentialBackoff::builder().build_with_max_retries(3);
        let client = ClientBuilder::new(client)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .build();
        state.stream_reqwest_pool.write().await.insert(proxy_key, client.clone());
        client
    };
    anyhow::Ok(client)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn emby_credential_redirects_stay_on_the_same_upstream() {
        use axum::{Router, http::{HeaderMap, Uri}, response::{IntoResponse, Redirect}, routing::get};

        let router = Router::new().fallback(get(|uri: Uri, headers: HeaderMap| async move {
            match uri.path() {
                "/proxy/http://media.example/start" => Redirect::temporary("/proxy/http://media.example/finish").into_response(),
                "/proxy/http://media.example/finish" => {
                    assert_eq!(headers["x-emby-token"], "test-token");
                    assert_eq!(headers["authorization"], r#"MediaBrowser Token="test-token""#);
                    "ok".into_response()
                },
                "/proxy/http://media.example/redirect" => Redirect::temporary("/proxy/https://cdn.example/finish").into_response(),
                "/external" => Redirect::temporary("http://localhost:1/elsewhere").into_response(),
                _ => panic!("unexpected redirect target: {uri}"),
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy()
            .redirect(reqwest::redirect::Policy::custom(emby_api_redirect))
            .timeout(tokio::time::Duration::from_secs(5)).build().unwrap();
        for (path, status) in [
            ("/proxy/http://media.example/start", reqwest::StatusCode::OK),
            ("/proxy/http://media.example/redirect", reqwest::StatusCode::TEMPORARY_REDIRECT),
            ("/external", reqwest::StatusCode::TEMPORARY_REDIRECT),
        ] {
            let response = client.get(format!("{base}{path}"))
                .header("x-emby-token", "test-token")
                .header("authorization", r#"MediaBrowser Token="test-token""#)
                .send().await.unwrap();
            assert_eq!(response.status(), status, "{path}");
        }
        server.abort();
    }
}
