import { defineStore } from 'pinia';
import { invoke } from '@tauri-apps/api/core';

export const usePlayHistory = defineStore('playHistory', () => {
    async function pagePlayHistory(body: PagePlayHistoryParam): Promise<[number, PlayHistory[]]> {
        return invoke('page_play_history', {body});
    }

    async function updatePlayHistory(playHistory: PlayHistory): Promise<number> {
        return invoke('update_play_history', {body: playHistory});
    }

    return { updatePlayHistory, pagePlayHistory }
})

export interface PlayHistory {
    id?: string,
    create_time?: string,
    update_time?: string,

    emby_server_id?: string,
    emby_server_name?: string,
    item_type?: string,
    item_id?: string,
    item_name?: string,
    series_id?: string,
    series_name?: string,
    played_duration?: number,
    pinned?: number,
}

export interface PagePlayHistoryParam {
    page_number: number,
    page_size: number,
    emby_server_id?: string,
    series_name?: string,
    item_name?: string,
}