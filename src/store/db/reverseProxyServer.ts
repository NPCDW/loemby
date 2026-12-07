import { defineStore } from 'pinia';
import { invoke } from '@tauri-apps/api/core';

export const useReverseProxyServer = defineStore('reverseProxyServer', () => {
    async function listAllReverseProxyServer(): Promise<ReverseProxyServer[]> {
        return invoke('list_all_reverse_proxy_server');
    }

    async function addReverseProxyServer(reverseProxyServer: ReverseProxyServer): Promise<unknown> {
        return invoke('add_reverse_proxy_server', {body: reverseProxyServer});
    }

    async function updateReverseProxyServer(reverseProxyServer: ReverseProxyServer): Promise<unknown> {
        return invoke('update_reverse_proxy_server', {body: reverseProxyServer});
    }

    async function delReverseProxyServer(id: string): Promise<unknown> {
        return invoke('delete_reverse_proxy_server', {id: id});
    }

    return { delReverseProxyServer, addReverseProxyServer, updateReverseProxyServer, listAllReverseProxyServer }
})

export interface ReverseProxyServer {
    id?: string,
    create_time?: string,

    name?: string,
    url?: string,

    // 前端展示字段
    location?: string,
}
