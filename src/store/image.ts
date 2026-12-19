import { defineStore } from 'pinia';
import { ref } from 'vue';
import { BaseItem, EpisodeItem, MediaLibraryItem } from '../api/embyApi';
import { useGlobalConfig } from './db/globalConfig';
import { useRuntimeConfig } from './runtimeConfig';
import { getPageRequestScopeId } from '../util/pageRequestScope';

export const useImage = defineStore('image', () => {
    const images = ref<{[key: string]: string}>({})

    function getImageUrl(imageKey: string) {
        const imageUrl = images.value[imageKey];
        const requestScope = getPageRequestScopeId();
        if (!imageUrl || !requestScope) {
            return imageUrl;
        }
        return `${imageUrl}&request_scope=${encodeURIComponent(requestScope)}`;
    }

    async function loadImage(imageKey: string, embyServerId: string, itemId: string, imageType: string) {
        const disabledImage = await useGlobalConfig().getGlobalConfigValue("disabledImage") || 'off'
        if (disabledImage == 'on') {
            return;
        }
        let port = useRuntimeConfig().runtimeConfig!.axum_port;
        let url = `http://127.0.0.1:${port}/image/emby?emby_server_id=${embyServerId}&item_id=${itemId}&image_type=${imageType}`;
        images.value[imageKey] = url
        return images.value[imageKey];
    }

    async function loadLogo(embyServerId: string, item: EpisodeItem) {
        const imageKey = embyServerId + ':logo:' + item.Id
        if (images.value[imageKey]) {
            return images.value[imageKey];
        }
        if (item.ParentLogoItemId) {
            loadImage(imageKey, embyServerId, item.ParentLogoItemId, 'Logo')
        } else if (item.ImageTags && item.ImageTags.Logo) {
            loadImage(imageKey, embyServerId, item.Id, 'Logo')
        }
    }

    async function loadCover(embyServerId: string, item: BaseItem | MediaLibraryItem) {
        const imageKey = embyServerId + ':cover:' + item.Id
        if (images.value[imageKey]) {
            return images.value[imageKey];
        }
        let loaded = false;
        if (item.ImageTags) {
            if (item.ImageTags.Primary) {
                loaded = true;
                loadImage(imageKey, embyServerId, item.Id, 'Primary')
            } else if (item.ImageTags.Thumb) {
                loaded = true;
                loadImage(imageKey, embyServerId, item.Id, 'Thumb')
            } else if (item.ImageTags.Art) {
                loaded = true;
                loadImage(imageKey, embyServerId, item.Id, 'Art')
            } else if (item.ImageTags.Banner) {
                loaded = true;
                loadImage(imageKey, embyServerId, item.Id, 'Banner')
            } else if (item.ImageTags.Logo) {
                loaded = true;
                loadImage(imageKey, embyServerId, item.Id, 'Logo')
            }
        }
        if (!loaded) {
            if ((item as EpisodeItem).SeriesPrimaryImageTag) {
                loadImage(imageKey, embyServerId, (item as EpisodeItem).SeriesId, 'Primary')
            } else if ((item as EpisodeItem).ParentThumbItemId) {
                loadImage(imageKey, embyServerId, (item as EpisodeItem).ParentThumbItemId, 'Thumb')
            }
        }
    }

    async function loadParentCover(embyServerId: string, item: EpisodeItem) {
        const imageKey = embyServerId + ':parent-cover:' + item.Id
        if (images.value[imageKey]) {
            return images.value[imageKey];
        }
        if (item.SeriesPrimaryImageTag) {
            let parentCoverKey = embyServerId + ':cover:' + item.SeriesId;
            if (images.value[parentCoverKey]) {
                return images.value[parentCoverKey];
            }
            loadImage(imageKey, embyServerId, item.SeriesId, 'Primary')
        } else if (item.ParentThumbItemId) {
            let parentCoverKey = embyServerId + ':cover:' + item.SeasonId;
            if (images.value[parentCoverKey]) {
                return images.value[parentCoverKey];
            }
            loadImage(imageKey, embyServerId, item.ParentThumbItemId, 'Thumb')
        } else if (item.ImageTags?.Primary) {
            loadImage(imageKey, embyServerId, item.Id, 'Primary')
        }
    }

    async function loadIcon(icon_url: string) {
        let port = useRuntimeConfig().runtimeConfig!.axum_port;
        return `http://127.0.0.1:${port}/image/icon?image_url=${encodeURIComponent(icon_url)}`;
    }

    return { images, getImageUrl, loadIcon, loadLogo, loadCover, loadParentCover }
})
