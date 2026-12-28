import { listen } from '@tauri-apps/api/event';
import { defineStore } from 'pinia'
import { ElLink, ElMessage, ElMessageBox, ElNotification } from 'element-plus';
import { h, ref, VNode } from 'vue';
import dayjs from 'dayjs'
import 'dayjs/locale/zh-cn'
import { useEventBus } from './eventBus';
import { generateGuid } from '../util/uuid_util';
import invokeApi from '../api/invokeApi';
import { useGlobalConfig } from './db/globalConfig';
import { useRouter } from 'vue-router';
import { usePlaybackStatus } from './playbackStatus';

export const useNotifyCenter = defineStore('notifyCenter', () => {
    const notifyMessages = ref<NotifyMessage[]>([])
    
    // 从 sessionStorage 中读取保存的原始消息
    const loadRawMessagesFromStorage = (): TauriNotify[] => {
        try {
            const stored = sessionStorage.getItem('rawNotifyMessages');
            if (stored) {
                return JSON.parse(stored);
            }
        } catch (e) {
            console.error('Failed to load raw messages from storage:', e);
        }
        return [];
    };

    // 保存原始消息到 sessionStorage
    const saveRawMessagesToStorage = (payload: TauriNotify) => {
        try {
            // 保存原始消息
            rawMessages.value.push(payload);
            // 限制消息数量并保存到 sessionStorage
            if (rawMessages.value.length > 50) {
                rawMessages.value = rawMessages.value.slice(-50);
            }
            sessionStorage.setItem('rawNotifyMessages', JSON.stringify(rawMessages.value));
        } catch (e) {
            console.error('Failed to save raw messages to storage:', e);
        }
    };

    // 初始化时加载并处理保存的原始消息
    const initMessages = () => {
        const rawMessages = loadRawMessagesFromStorage();
        rawMessages.forEach(payload => {
            processTauriNotify(payload, true);
        });
    };

    // 存储原始消息的数组
    const rawMessages = ref<TauriNotify[]>(loadRawMessagesFromStorage());
    
    function push(message: NotifyMessage) {
        const updatedMessage = { ...message, updatedAt: Date.now() }
        for (let i = notifyMessages.value.length - 1; i >= 0; i--) {
            if (notifyMessages.value[i].id === message.id) {
                notifyMessages.value[i] = updatedMessage
                useEventBus().emit('notifyMessageChange', {force_open: true})
                return
            }
        }
        notifyMessages.value.push(updatedMessage)
        useEventBus().emit('notifyMessageChange', {force_open: true})
    }
    
    async function listen_tauri_notify() {
        initMessages()
        listen<TauriNotify>('tauri_notify', (event) => {
            console.log("tauri tauri_notify event", event)
            const payload = event.payload;
            payload.datetime = dayjs().locale('zh-cn').format("HH:mm:ss")
            // 处理消息
            processTauriNotify(payload);
            // 保存原始消息
            saveRawMessagesToStorage(payload);
        });
    }
    
    // 获取 YamTrack 服务地址（取设置中 yamtrack_sync_url 的 origin）
    async function getYamTrackBaseUrl() {
        const yamtrackSyncUrl = await useGlobalConfig().getGlobalConfigValue("yamtrack_sync_url");
        if (!yamtrackSyncUrl) {
            return "";
        }
        try {
            return new URL(yamtrackSyncUrl).origin;
        } catch (e) {
            return yamtrackSyncUrl.replace(/\/+$/, "");
        }
    }

    // 处理 Tauri 通知消息
    async function processTauriNotify(payload: TauriNotify, isPageRefresh: boolean = false) {
        if (payload.event_type === 'ElMessage' && !isPageRefresh) {
            ElMessage({
                type: payload.message_type as "success" | "info" | "warning" | "error",
                message: payload.message
            });
        } else if (payload.event_type === 'ElNotification' && !isPageRefresh) {
            ElNotification({
                type: payload.message_type as "success" | "info" | "warning" | "error",
                title: payload.title,
                message: payload.message
            });
        } else if (payload.event_type === 'ElMessageBox' && !isPageRefresh) {
            ElMessageBox({
                title: payload.title,
                message: payload.message
            });
        } else if (payload.event_type === 'TraktNotify') {
            if (payload.message_type == 'error') {
                push({
                    id: generateGuid(),
                    username: "trakt",
                    datetime: payload.datetime!,
                    level: "danger",
                    content: payload.message,
                })
                return
            }
            const json: TraktScrobbleResponse = JSON.parse(payload.message);
            let message: VNode[] = []
            if (payload.message_type == 'start') {
                message.push(h('div', null, "开始播放"))
            } else {
                message.push(h('div', null, '停止播放，同步播放进度' + json.progress + '%'))
            }
            if (json.movie) {
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://trakt.tv/movies/${json.movie?.ids.slug}`)}, () => `${json.movie?.title} (${json.movie?.year})`)))
            } else if (json.episode) {
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://trakt.tv/shows/${json.show?.ids.slug}`)}, () => `${json.show?.title} (${json.show?.year})`)))
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://trakt.tv/shows/${json.show?.ids.slug}/seasons/${json.episode?.season}/episodes/${json.episode?.number}`)}, () => `S${json.episode?.season}E${json.episode?.number}. ${json.episode?.title}`)))
            }
            push({
                id: "trakt-" + json.movie?.ids.slug + "-" + json.show?.ids.slug + "-" + json.episode?.season + "-" + json.episode?.number,
                username: "trakt",
                datetime: payload.datetime!,
                content: h('div', null, message),
            })
        } else if (payload.event_type === 'SimklNotify') {
            if (payload.message_type == 'error') {
                push({
                    id: generateGuid(),
                    username: "simkl",
                    datetime: payload.datetime!,
                    level: "danger",
                    content: payload.message,
                })
                return
            }
            const json: SimklScrobbleResponse = JSON.parse(payload.message);
            let message: VNode[] = []
            if (payload.message_type == 'start') {
                message.push(h('div', null, "开始播放"))
            } else {
                message.push(h('div', null, '停止播放，同步播放进度' + json.progress + '%'))
            }
            if (json.anime) {
                if (json.anime.anime_type === 'movie') {
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/movies/${json.anime?.ids.simkl}/${json.anime?.ids.slug}`)}, () => `${json.anime?.title} (${json.anime?.year})`)))
                } else if (json.anime.anime_type === 'tv') {
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/tv/${json.anime?.ids.simkl}/${json.anime?.ids.slug}`)}, () => `${json.anime?.title} (${json.anime?.year})`)))
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/tv/${json.anime?.ids.simkl}/${json.anime?.ids.slug}/season-${json.episode?.season}/episode-${json.episode?.number}`)}, () => `S${json.episode?.season}E${json.episode?.number}. ${json.episode?.title}`)))
                }
            } else {
                if (json.movie) {
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/movies/${json.movie?.ids.simkl}/${json.movie?.ids.slug}`)}, () => `${json.movie?.title} (${json.movie?.year})`)))
                } else if (json.episode) {
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/tv/${json.show?.ids.simkl}/${json.show?.ids.slug}`)}, () => `${json.show?.title} (${json.show?.year})`)))
                    message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`https://simkl.com/tv/${json.show?.ids.simkl}/${json.show?.ids.slug}/season-${json.episode?.season}/episode-${json.episode?.number}`)}, () => `S${json.episode?.season}E${json.episode?.number}. ${json.episode?.title}`)))
                }
            }
            push({
                id: "trakt-" + json.movie?.ids.slug + "-" + json.movie?.ids.simkl + "-" + json.show?.ids.slug + "-" + json.show?.ids.simkl + "-" + json.anime?.ids.slug + "-" + json.anime?.ids.simkl + "-" + json.episode?.season + "-" + json.episode?.number,
                username: "simkl",
                datetime: payload.datetime!,
                content: h('div', null, message),
            })
        } else if (payload.event_type === 'YamTrackNotify') {
            if (payload.message_type == 'error') {
                push({
                    id: generateGuid(),
                    username: "YamTrack",
                    datetime: payload.datetime!,
                    level: "danger",
                    content: payload.message,
                })
                return
            }
            const json: YamTrackResponse = JSON.parse(payload.message);
            if (!json.media_type) {
                push({
                    id: generateGuid(),
                    username: "YamTrack",
                    datetime: payload.datetime!,
                    level: "danger",
                    content: '404未找到媒体',
                })
                return
            }
            let message: VNode[] = []
            if (payload.message_type == 'start') {
                message.push(h('div', null, '开始播放'));
            } else {
                message.push(h('div', null, '停止播放'));
            }
            const yamtrack_base_url = await getYamTrackBaseUrl();
            if (json.movie) {
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`${yamtrack_base_url}/goto/tmdb/movie/${json.movie?.id}`)}, () => `${json.movie?.title} (${json.movie?.date.substring(0, 4)})`)))
            } else if (json.episode) {
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`${yamtrack_base_url}/goto/tmdb/tv/${json.show?.id}`)}, () => `${json.show?.title} (${json.show?.date.substring(0, 4)})`)))
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => invokeApi.open_url(`${yamtrack_base_url}/goto/tmdb/tv/${json.show?.id}/season/${json.episode?.season}/episode/${json.episode?.number}`)}, () => `S${json.episode?.season}E${json.episode?.number}. ${json.episode?.title}`)))
            }
            push({
                id: "YamTrack-" + json.source_url + "-" + json.episode?.season + "-" + json.episode?.number ,
                username: "YamTrack",
                datetime: payload.datetime!,
                "content": h('div', null, message)
            })
        } else if (payload.event_type === 'playingNotify') {
            const json: PlaybackNotifyParam = JSON.parse(payload.message);
            const playbackStatus = usePlaybackStatus();
            if (json.event === 'start') {
                playbackStatus.playbackStarted(json.emby_server_id, json.item_id);
            } else {
                playbackStatus.playbackStopped(json.emby_server_id, json.item_id);
            }
            let message: VNode[] = []
            if (json.event === 'start') {
                message.push(h('div', null, '开始播放'));
            } else {
                message.push(h('div', null, '停止播放'));
            }
            if (json.series_id) {
                message.push(h('div', null, h(ElLink, {underline: false, onClick: () => gotoSeries(json.emby_server_id, json.series_id!)}, () => `${json.series_name}`)))
            }
            message.push(h('div', null, h(ElLink, {underline: false, onClick: () => gotoEpisodes(json.emby_server_id, json.item_id)}, () => `${json.item_name}`)))
            push({
                id: "emby-" + json.emby_server_id + "-" + json.item_id,
                username: "embyServer",
                datetime: payload.datetime!,
                "embyServerId": json.emby_server_id,
                "content": h('div', null, message)
            })
            useEventBus().emit('playingNotify', json)
        } else if (payload.event_type === 'DownloadNotify') {
            const json: DownloadNotifyParam = JSON.parse(payload.message);
            let message: VNode[] = []
            message.push(h('div', null, h('b', null, json.title)))
            message.push(h('div', null, h('span', null, json.url)))
            push({
                id: generateGuid(),
                username: "loemby",
                datetime: payload.datetime!,
                content: h('div', null, message),
            })
        }
    }
    
    const router = useRouter()
    function gotoEpisodes(embyServerId: string, episodesId: string) {
        router.push('/nav/emby/' + embyServerId + '/episodes/' + episodesId)
    }
    function gotoSeries(embyServerId: string, seriesId: string) {
        router.push('/nav/emby/' + embyServerId + '/series/' + seriesId)
    }

    return { listen_tauri_notify, notifyMessages }
})

type TauriNotify = {
    event_type: string;
    message_type: string;
    title?: string;
    message: string;
    datetime?: string;
};

interface NotifyMessage {
    id: string,
    username: string,
    datetime: string,
    updatedAt?: number,
    icon?: string,
    embyServerId?: string,
    level?: "primary" | "success" | "warning" | "danger" | "info",
    content: string | VNode,
};

export interface PlaybackNotifyParam {
    emby_server_id: string;
    series_id?: string;
    series_name: string;
    item_id: string;
    item_name: string
    event: string;
}

interface DownloadNotifyParam {
    title: string;
    url: string;
}

interface TraktScrobbleResponse {
    progress: number,
    movie?: {
        title: string,
        year: number,
        ids: {
            slug: string,
        },
    },
    episode?: {
        title: string,
        season: number,
        number: number,
    },
    show?: {
        title: string,
        year: number,
        ids: {
            slug: string,
        },
    }
}

interface SimklScrobbleResponse {
    progress: number,
    movie?: {
        title: string,
        year: number,
        ids: {
            simkl: number,
            slug: string,
        },
    },
    episode?: {
        title: string,
        season: number,
        number: number,
    },
    show?: {
        title: string,
        year: number,
        ids: {
            simkl: number,
            slug: string,
        },
    }
    anime?: {
        title: string,
        year: number,
        anime_type: "movie" | "tv",
        ids: {
            simkl: number,
            slug: string,
        }
    }
}

interface YamTrackResponse {
    source: string,
    source_url: string,
    media_type: string,
    show?: {
        id: string,
        title: string,
        date: string,
    },
    episode?: {
        title: string,
        season: number,
        number: number,
    },
    movie?: {
        id: string,
        title: string,
        date: string,
    }
}
