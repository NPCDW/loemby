import { invoke } from '@tauri-apps/api/core';
import {RuntimeConfig} from "../store/runtimeConfig.ts";

async function getSysInfo(): Promise<string> {
    return invoke('get_sys_info');
}

interface PlayVideoParam {
    emby_server_id: string,
    series_id?: string,
    item_id: string,
    playback_position_ticks: number,
    use_direct_link: boolean,
    select_policy: string,
    video_select: number,
    audio_select: number,
    subtitle_select: number,
    version_select: number,
    download?: boolean,
}

async function call_player(param: PlayVideoParam): Promise<string> {
    return invoke('call_player', {body: param});
}

async function go_trakt_auth(): Promise<void> {
    return invoke('go_trakt_auth');
}

async function go_simkl_auth(): Promise<void> {
    return invoke('go_simkl_auth');
}

async function open_url(url: string): Promise<string> {
    return invoke('open_url', {url: url});
}

export interface UpdateInfo {
    version: string,
}

async function checkUpdate(): Promise<UpdateInfo | null> {
    return invoke('check_update');
}

async function installUpdate(version: string): Promise<void> {
    return invoke('install_update', {version});
}

async function restartApp(): Promise<void> {
    return invoke('restart_app', {});
}

export type StartupErrorKind = 'config_format' | 'db_connect' | 'db_migration';

export interface StartupError {
    kind: StartupErrorKind,
    version: string,
    title: string,
    message: string,
    detail: string,
    config_path?: string | null,
    db_type?: string | null,
    db_target?: string | null,
}

async function get_startup_error(): Promise<StartupError | null> {
    return invoke('get_startup_error', {});
}

async function retry_startup(): Promise<StartupError | null> {
    return invoke('retry_startup', {});
}

async function get_runtime_config(): Promise<RuntimeConfig> {
    return invoke('get_runtime_config', {});
}

async function clean_emby_image_cache(emby_server_id?: string): Promise<void> {
    return invoke('clean_emby_image_cache', {body: {emby_server_id}});
}

async function clean_icon_cache(): Promise<void> {
    return invoke('clean_icon_cache');
}

async function open_folder(path_type: string): Promise<void> {
    return invoke('open_folder', {body: {path_type}});
}

async function open_file(path_type: string): Promise<void> {
    return invoke('open_file', {body: {path_type}});
}

export default {
    getSysInfo, call_player, go_trakt_auth, go_simkl_auth, open_url, checkUpdate, installUpdate, restartApp, get_startup_error, retry_startup, get_runtime_config, clean_emby_image_cache, clean_icon_cache, open_folder, open_file
}
