use crate::{
    config::app_state::AppState,
    controller::emby_http_ctl::*,
    mapper::emby_server_mapper::{self, EmbyServer},
};

use super::{
    emby_http_svc::{
        self, EmbyGetAudioStreamUrlParam, EmbyGetDirectStreamUrlParam, EmbyGetSubtitleStreamUrlParam,
        EmbyGetVideoStreamUrlParam, EmbyPlayingParam, EmbyPlayingProgressParam, EmbyPlayingStoppedParam,
    },
    jellyfin_http_svc as jellyfin,
};

pub(crate) fn is_jellyfin(server: &EmbyServer) -> bool {
    server.server_type.as_deref() == Some("Jellyfin")
}

async fn get_server(id: &str, state: &tauri::State<'_, AppState>) -> anyhow::Result<EmbyServer> {
    emby_server_mapper::get_cache(id, state).await.ok_or_else(|| anyhow::anyhow!("emby_server not found"))
}

pub(crate) fn authorization_headers(server: &EmbyServer) -> reqwest::header::HeaderMap {
    if is_jellyfin(server) {
        jellyfin::authorization_headers(server, server.auth_token.as_deref())
    } else {
        emby_http_svc::emby_request_headers(server)
    }
}

pub async fn get_server_info(
    param: EmbyGetServerInfoParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_server_info(&server)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_server_info(param, state).await
    }
}

pub async fn authenticate_by_name(
    param: EmbyAuthenticateByNameParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::authenticate_by_name(&server)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::authenticate_by_name(param, state).await
    }
}

pub async fn logout(param: EmbyLogoutParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::logout(&server)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::logout(param, state).await
    }
}

pub async fn search(param: EmbySearchParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::search(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::search(param, state).await
    }
}

pub async fn get_continue_play_list(
    param: EmbyGetContinuePlayListParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_continue_play_list(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_continue_play_list(param, state).await
    }
}

pub async fn get_favorite_list(
    param: EmbyGetFavoriteListParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_favorite_list(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_favorite_list(param, state).await
    }
}

pub async fn next_up(param: EmbyNextUpParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::next_up(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::next_up(param, state).await
    }
}

pub async fn get_media_library_list(
    param: EmbyGetMediaLibraryListParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_media_library_list(&server)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_media_library_list(param, state).await
    }
}

pub async fn get_media_library_child_latest(
    param: EmbyGetMediaLibraryChildLatestParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_media_library_child_latest(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_media_library_child_latest(param, state).await
    }
}

pub async fn get_media_library_child(
    param: EmbyGetMediaLibraryChildParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::get_media_library_child(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::get_media_library_child(param, state).await
    }
}

pub async fn count(param: EmbyCountParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::count(&server)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::count(param, state).await
    }
}

pub async fn seasons(param: EmbySeasonsParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::seasons(&server, &param.series_id)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::seasons(param, state).await
    }
}

pub async fn episodes(param: EmbyEpisodesParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::episodes(&server, param)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::episodes(param, state).await
    }
}

pub async fn star(param: EmbyStarParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::user_item_state(&server, reqwest::Method::POST, "UserFavoriteItems", &param.item_id)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::star(param, state).await
    }
}

pub async fn unstar(param: EmbyUnstarParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::user_item_state(&server, reqwest::Method::DELETE, "UserFavoriteItems", &param.item_id)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::unstar(param, state).await
    }
}

pub async fn played(param: EmbyPlayedParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::user_item_state(&server, reqwest::Method::POST, "UserPlayedItems", &param.item_id)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::played(param, state).await
    }
}

pub async fn unplayed(param: EmbyUnplayedParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::user_item_state(&server, reqwest::Method::DELETE, "UserPlayedItems", &param.item_id)?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::unplayed(param, state).await
    }
}

pub async fn playing(param: EmbyPlayingParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::playback_report(
            &server, None, &param.item_id, &param.media_source_id, &param.play_session_id, param.position_ticks,
        )?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::playing(param, state).await
    }
}

pub async fn playing_progress(
    param: EmbyPlayingProgressParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::playback_report(
            &server,
            Some("Progress"),
            &param.item_id,
            &param.media_source_id,
            &param.play_session_id,
            param.position_ticks,
        )?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::playing_progress(param, state).await
    }
}

pub async fn playing_stopped(
    param: EmbyPlayingStoppedParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        let request = jellyfin::playback_report(
            &server,
            Some("Stopped"),
            &param.item_id,
            &param.media_source_id,
            &param.play_session_id,
            param.position_ticks,
        )?;
        jellyfin::send_jellyfin_request(request, &server, state).await
    } else {
        emby_http_svc::playing_stopped(param, state).await
    }
}

pub async fn items(
    param: EmbyItemsParam, state: &tauri::State<'_, AppState>, use_cache: bool,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::items(&server, &param.item_id, state, use_cache).await
    } else {
        emby_http_svc::items(param, state, use_cache).await
    }
}

pub async fn playback_info(param: EmbyPlaybackInfoParam, state: &tauri::State<'_, AppState>) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::playback_info(&server, &param.item_id, state).await
    } else {
        emby_http_svc::playback_info(param, state).await
    }
}

pub async fn hide_from_resume(
    param: EmbyHideFromResumeParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    anyhow::ensure!(!is_jellyfin(&server), "Jellyfin 不支持隐藏继续观看记录");
    emby_http_svc::hide_from_resume(param, state).await
}

pub async fn get_direct_stream_url(
    param: EmbyGetDirectStreamUrlParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::get_direct_stream_url(&server, &param.direct_stream_url)
    } else {
        emby_http_svc::get_direct_stream_url(param, state).await
    }
}

pub async fn get_video_stream_url(
    param: EmbyGetVideoStreamUrlParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::get_video_stream_url(&server, param)
    } else {
        emby_http_svc::get_video_stream_url(param, state).await
    }
}

pub async fn get_audio_stream_url(
    param: EmbyGetAudioStreamUrlParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::get_audio_stream_url(&server, param)
    } else {
        emby_http_svc::get_audio_stream_url(param, state).await
    }
}

pub async fn get_subtitle_stream_url(
    param: EmbyGetSubtitleStreamUrlParam, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(&param.emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::get_subtitle_stream_url(&server, param)
    } else {
        emby_http_svc::get_subtitle_stream_url(param, state).await
    }
}

pub async fn get_image_url(
    emby_server_id: &str, item_id: &str, image_type: &str, state: &tauri::State<'_, AppState>,
) -> anyhow::Result<String> {
    let server = get_server(emby_server_id, state).await?;
    if is_jellyfin(&server) {
        jellyfin::get_image_url(&server, item_id, image_type)
    } else {
        emby_http_svc::get_image_url(emby_server_id, item_id, image_type, state).await
    }
}

#[cfg(test)]
mod tests {
    use super::{authorization_headers, is_jellyfin};
    use crate::mapper::emby_server_mapper::EmbyServer;

    #[test]
    fn authentication_headers_follow_server_type() {
        for (server_type, is_jellyfin_type) in [(None, false), (Some("Emby"), false), (Some("Jellyfin"), true)] {
            let server = EmbyServer {
                server_type: server_type.map(String::from),
                auth_token: Some("token".into()),
                user_agent: Some("test-agent".into()),
                client: Some("test".into()),
                device: Some("device".into()),
                device_id: Some("device-id".into()),
                client_version: Some("1.0".into()),
                base_url: Some("https://media.example".into()),
                ..Default::default()
            };
            assert_eq!(is_jellyfin(&server), is_jellyfin_type);
            let headers = authorization_headers(&server);
            assert_eq!(headers.contains_key("authorization"), is_jellyfin_type);
            assert_eq!(headers.contains_key("x-emby-token"), !is_jellyfin_type);
        }
    }
}
