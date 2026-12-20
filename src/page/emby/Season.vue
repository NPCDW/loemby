<template>
    <el-scrollbar class="page-shell season-page">
        <el-skeleton :loading="seasonLoading" animated>
            <template #template>
                <section class="season-hero season-hero-skeleton">
                    <el-skeleton-item variant="image" class="season-cover-skeleton" />
                    <div class="season-summary-skeleton">
                        <el-skeleton-item variant="text" style="width: 120px; height: 14px;" />
                        <el-skeleton-item variant="h1" style="width: 62%; height: 42px; margin-top: 14px;" />
                        <div class="season-meta-skeleton">
                            <el-skeleton-item variant="button" style="width: 90px; height: 28px;" />
                            <el-skeleton-item variant="button" style="width: 110px; height: 28px;" />
                            <el-skeleton-item variant="button" style="width: 100px; height: 28px;" />
                        </div>
                        <el-skeleton-item variant="text" style="width: 100%; height: 16px; margin-top: 24px;" />
                        <el-skeleton-item variant="text" style="width: 94%; height: 16px; margin-top: 10px;" />
                        <el-skeleton-item variant="text" style="width: 76%; height: 16px; margin-top: 10px;" />
                    </div>
                </section>
            </template>
            <section v-if="currentSeason" class="season-hero">
                <div class="season-cover-wrap loe-cover-img">
                    <img
                        v-lazy="useImage().getImageUrl(embyServerId + ':cover:' + currentSeason.Id)"
                        class="season-cover"
                        :alt="currentSeason.Name" />
                    <span v-if="currentSeason.UserData?.Played" class="season-completed-badge" aria-label="已播放">
                        <el-icon color="#67C23A" :size="22"><i-ep-CircleCheckFilled /></el-icon>
                    </span>
                </div>
                <div class="season-summary">
                    <button v-if="currentSeason.SeriesId" class="season-parent-link" type="button" @click="gotoSeries(currentSeason.SeriesId)">
                        <el-icon><i-ep-ArrowLeft /></el-icon>
                        <span>{{ currentSeason.SeriesName || '返回剧集' }}</span>
                    </button>
                    <h1>{{ seasonTitle }}</h1>
                    <div class="season-meta-row">
                        <el-tag v-if="currentSeason.ProductionYear" round disable-transitions type="info">{{ currentSeason.ProductionYear }}</el-tag>
                        <el-tag round disable-transitions type="info">{{ episodesTotal }} 集</el-tag>
                        <el-tag v-if="currentSeason.UserData?.UnplayedItemCount" round disable-transitions type="warning">{{ currentSeason.UserData.UnplayedItemCount }} 集未播放</el-tag>
                    </div>
                    <div v-if="currentSeason.Overview" class="season-overview">
                        {{ currentSeason.Overview }}
                    </div>
                    <div v-else class="season-overview season-overview-empty">暂无简介</div>
                    <div class="season-actions">
                        <el-button class="season-action-button" :disabled="playedLoading[currentSeason.Id] || !currentSeason.UserData" @click="played(currentSeason)">
                            <el-icon color="#67C23A" :size="18" :class="playedLoading[currentSeason.Id] ? 'is-loading' : ''" v-if="currentSeason.UserData?.Played"><i-ep-CircleCheckFilled /></el-icon>
                            <el-icon :size="18" :class="playedLoading[currentSeason.Id] ? 'is-loading' : ''" v-else><i-ep-CircleCheck /></el-icon>
                            <span>已播放</span>
                        </el-button>
                        <el-button class="season-action-button" :disabled="starLoading[currentSeason.Id] || !currentSeason.UserData" @click="star(currentSeason)">
                            <el-icon color="#E6A23C" :size="18" :class="starLoading[currentSeason.Id] ? 'is-loading' : ''" v-if="currentSeason.UserData?.IsFavorite"><i-ep-StarFilled /></el-icon>
                            <el-icon :size="18" :class="starLoading[currentSeason.Id] ? 'is-loading' : ''" v-else><i-ep-Star /></el-icon>
                            <span>收藏</span>
                        </el-button>
                    </div>
                </div>
            </section>
        </el-skeleton>

        <section class="season-episodes-section">
            <div class="season-section-heading">
                <div>
                    <span class="section-mark"></span>
                    <h2>剧集</h2>
                    <el-tag v-if="episodesTotal" round disable-transitions class="section-count">{{ episodesTotal }}</el-tag>
                </div>
            </div>
            <el-skeleton :loading="episodesLoading" animated>
                <template #template>
                    <div class="season-episode-grid">
                        <el-card v-for="i in 12" :key="i" class="season-card-skeleton">
                            <el-skeleton-item variant="text" style="width: 76%; height: 20px;" />
                            <el-skeleton-item variant="text" style="width: 48%; height: 15px; margin-top: 18px;" />
                            <div class="season-card-skeleton-footer">
                                <el-skeleton-item variant="circle" style="width: 24px; height: 24px;" />
                                <el-skeleton-item variant="button" style="width: 70px; height: 32px;" />
                            </div>
                        </el-card>
                    </div>
                </template>
                <div v-if="episodesList.length" class="season-episode-grid">
                    <ItemCard v-for="episodeItem in episodesList" :key="episodeItem.Id" :item="episodeItem" :embyServerId="embyServerId" />
                </div>
                <el-empty v-else-if="!episodesLoading" description="本季暂无剧集" />
            </el-skeleton>
            <el-pagination
                v-if="episodesTotal > episodesPageSize"
                class="season-pagination"
                v-model:current-page="episodesCurrentPage"
                v-model:page-size="episodesPageSize"
                layout="total, prev, pager, next, jumper"
                :total="episodesTotal"
                @current-change="handleEpisodesPageChange" />
        </section>

        <section v-if="currentSeason?.ProviderIds && Object.keys(currentSeason.ProviderIds).length" class="season-provider-section media-provider-card">
            <div class="media-provider-card-title">
                <span class="media-provider-card-mark"></span>
                <span>外部标签</span>
            </div>
            <div class="media-provider-tags">
                <el-tag v-for="(value, key) in currentSeason.ProviderIds" :key="key" disable-transitions class="media-provider-tag">
                    <span class="media-provider-key">{{ key }}</span>
                    <span class="media-provider-sep">:</span>
                    <span class="media-provider-value">{{ value }}</span>
                </el-tag>
            </div>
        </section>

        <section v-if="currentSeason?.ExternalUrls?.length" class="season-links-section">
            <div class="season-section-heading">
                <div>
                    <span class="section-mark"></span>
                    <h2>外部链接</h2>
                </div>
                <span class="section-caption">来自媒体服务器的外部信息</span>
            </div>
            <div class="season-links">
                <el-tooltip v-for="externalUrl in currentSeason.ExternalUrls" :key="externalUrl.Url" :content="externalUrl.Url" placement="bottom" effect="light">
                    <button type="button" class="season-external-link" @click="invokeApi.open_url(externalUrl.Url)">
                        <svg-icon v-if="externalUrl.Url.indexOf('imdb.com') !== -1" name="imdb" class="season-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('themoviedb.org') !== -1" name="tmdb" class="season-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('thetvdb.com') !== -1" name="tvdb" class="season-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('trakt.tv') !== -1" name="trakt" class="season-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('myanimelist.net') !== -1" name="myanimelist" class="season-external-icon" />
                        <img v-else-if="externalUrl.Url.indexOf('anidb.net') !== -1" src="../../icons/anidb.png" class="season-external-icon" />
                        <i-ep-Link v-else class="season-external-icon" />
                        <span>{{ externalUrl.Name }}</span>
                    </button>
                </el-tooltip>
            </div>
        </section>
    </el-scrollbar>
</template>

<script lang="ts" setup>
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import embyApi, { EmbyPageList, EpisodeItem, SeasonItem, UserData } from '../../api/embyApi'
import ItemCard from '../../components/ItemCard.vue'
import invokeApi from '../../api/invokeApi'
import { useImage } from '../../store/image'
import { isPageRequestCancelled } from '../../util/pageRequestScope'

const route = useRoute()
const router = useRouter()
const embyServerId = String(route.params.embyId)
const seasonId = String(route.params.seasonId)

const currentSeason = ref<SeasonItem>()
const seasonLoading = ref(true)
const episodesLoading = ref(true)
const episodesList = ref<EpisodeItem[]>([])
const episodesCurrentPage = ref(1)
const episodesPageSize = ref(12)
const episodesTotal = ref(0)
const starLoading = ref<Record<string, boolean>>({})
const playedLoading = ref<Record<string, boolean>>({})

const seasonTitle = computed(() => {
    if (!currentSeason.value) return ''
    if (currentSeason.value.IndexNumber === undefined || currentSeason.value.IndexNumber === null) {
        return currentSeason.value.Name
    }
    return 'S' + currentSeason.value.IndexNumber + ' · ' + currentSeason.value.Name
})

function gotoSeries(seriesId: string) {
    router.push('/nav/emby/' + embyServerId + '/series/' + seriesId)
}

function star(item: SeasonItem) {
    if (!item.UserData) return
    starLoading.value[item.Id] = true
    const request = item.UserData.IsFavorite
        ? embyApi.unstar(embyServerId, item.Id)
        : embyApi.star(embyServerId, item.Id)
    request.then(response => {
        const json: UserData = JSON.parse(response)
        item.UserData!.IsFavorite = json.IsFavorite
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('标记收藏信息失败' + error)
    }).finally(() => starLoading.value[item.Id] = false)
}

function played(item: SeasonItem) {
    if (!item.UserData) return
    playedLoading.value[item.Id] = true
    const request = item.UserData.Played
        ? embyApi.unplayed(embyServerId, item.Id)
        : embyApi.played(embyServerId, item.Id)
    request.then(response => {
        const json: UserData = JSON.parse(response)
        item.UserData!.Played = json.Played
        if (json.UnplayedItemCount !== undefined) item.UserData!.UnplayedItemCount = json.UnplayedItemCount
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('更新播放状态失败' + error)
    }).finally(() => playedLoading.value[item.Id] = false)
}

async function getEpisodes(page = episodesCurrentPage.value) {
    if (!currentSeason.value?.SeriesId) {
        episodesLoading.value = false
        return
    }
    episodesLoading.value = true
    episodesCurrentPage.value = page
    return embyApi.episodes(
        embyServerId,
        currentSeason.value.SeriesId,
        currentSeason.value.Id,
        (page - 1) * episodesPageSize.value,
        episodesPageSize.value,
    ).then(response => {
        const json: EmbyPageList<EpisodeItem> = JSON.parse(response)
        episodesList.value = json.Items
        episodesTotal.value = json.TotalRecordCount
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('获取季剧集失败' + error)
    }).finally(() => episodesLoading.value = false)
}

function handleEpisodesPageChange(page: number) {
    getEpisodes(page)
}

async function loadSeason() {
    seasonLoading.value = true
    return embyApi.items(embyServerId, seasonId).then(async response => {
        const season: SeasonItem = JSON.parse(response)
        currentSeason.value = season
        useImage().loadCover(embyServerId, season)
        await getEpisodes(1)
    }).catch(error => {
        episodesLoading.value = false
        if (!isPageRequestCancelled(error)) ElMessage.error('获取季详情失败' + error)
    }).finally(() => seasonLoading.value = false)
}

loadSeason()
</script>

<style scoped>
.season-page {
    height: 100%;
    padding: 18px 24px 36px;
    box-sizing: border-box;
}

.season-hero,
.season-links-section,
.season-episodes-section {
    width: 100%;
    max-width: var(--page-content-max-width);
    box-sizing: border-box;
    margin: 0 auto 22px;
}

.season-hero {
    display: flex;
    gap: 28px;
    padding: 24px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 14px;
    background: linear-gradient(135deg, rgba(64, 158, 255, 0.12), rgba(29, 29, 29, 0.4) 42%, var(--el-bg-color-overlay, #1d1d1d));
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.16);
}

.season-cover-wrap {
    position: relative;
    flex: 0 0 220px;
    width: 220px;
    height: 310px;
    align-self: flex-start;
    overflow: visible;
}

.season-cover {
    width: 220px;
    height: 310px;
    object-fit: cover;
    border-radius: 10px;
    background: var(--el-fill-color-light, #262727);
}

.season-completed-badge {
    position: absolute;
    top: 10px;
    right: 10px;
    display: flex;
    width: 28px;
    height: 28px;
    align-items: center;
    justify-content: center;
}

.season-summary {
    min-width: 0;
    flex: 1;
    padding: 3px 8px 0 0;
}

.season-parent-link {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0;
    border: 0;
    color: var(--el-color-primary, #409eff);
    background: transparent;
    font-size: 13px;
    cursor: pointer;
}

.season-parent-link:hover {
    color: var(--el-color-primary-light-3, #79bbff);
}

.season-eyebrow {
    margin-top: 22px;
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
    letter-spacing: 0.18em;
}

.season-summary h1 {
    margin: 8px 0 16px;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: clamp(26px, 3vw, 38px);
    line-height: 1.2;
}

.season-meta-row,
.season-actions,
.season-links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 9px;
}

.season-overview {
    margin: 22px 0;
    color: var(--el-text-color-regular, #cfd3dc);
    font-size: 14px;
    line-height: 1.8;
    white-space: pre-line;
}

.season-overview-empty {
    color: var(--el-text-color-secondary, #909399);
}

.season-action-button {
    border-color: var(--el-border-color-extra-light, #2b2b2c);
    background: transparent;
    color: var(--el-text-color-regular, #cfd3dc);
}

.season-action-button:hover {
    border-color: var(--el-color-primary-light-5, #3375b9);
    color: var(--el-color-primary, #409eff);
    background: var(--el-color-primary-light-9, #18222c);
}

.section-caption {
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
}

.season-provider-section {
    max-width: var(--page-content-max-width);
    margin: 0 auto 22px;
}

.season-links-section,
.season-episodes-section {
    padding: 19px 22px 22px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 12px;
    background: var(--el-bg-color-overlay, #1d1d1d);
}

.season-section-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 16px;
}

.season-section-heading > div {
    display: flex;
    align-items: center;
    gap: 9px;
}

.section-mark {
    width: 4px;
    height: 18px;
    border-radius: 3px;
    background: var(--el-color-primary, #409eff);
}

.season-section-heading h2 {
    margin: 0;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: 17px;
}

.section-count {
    color: var(--el-text-color-secondary, #909399);
    background: var(--el-fill-color-light, #262727);
    border-color: var(--el-border-color-extra-light, #2b2b2c);
}

.season-external-link {
    display: inline-flex;
    width: 92px;
    height: 78px;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: 1px solid var(--el-border-color-extra-light, #2b2b2c);
    border-radius: 9px;
    color: var(--el-text-color-secondary, #909399);
    background: var(--el-fill-color-light, #262727);
    cursor: pointer;
    transition: all 0.2s ease;
}

.season-external-link:hover {
    border-color: var(--el-color-primary-light-5, #3375b9);
    color: var(--el-color-primary, #409eff);
    transform: translateY(-2px);
}

.season-external-icon {
    width: 34px;
    height: 34px;
}

.season-external-link span {
    overflow: hidden;
    max-width: 78px;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
}

.season-episode-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
}

.season-pagination {
    display: flex;
    justify-content: center;
    margin-top: 18px;
}

.season-card-skeleton {
    width: 293px;
    min-height: 142px;
    padding: 18px;
    box-sizing: border-box;
    background: var(--el-bg-color-overlay, #1d1e1f);
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    box-shadow: none;
}

.season-episode-grid .season-card-skeleton {
    margin: 0;
}

.season-card-skeleton-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 25px;
}

.season-hero-skeleton {
    min-height: 358px;
}

.season-cover-skeleton {
    flex: 0 0 220px;
    width: 220px;
    height: 310px;
    border-radius: 10px;
}

.season-summary-skeleton {
    flex: 1;
    padding-top: 8px;
}

.season-meta-skeleton {
    display: flex;
    gap: 9px;
    margin-top: 20px;
}

@media (max-width: 720px) {
    .season-page {
        padding: 12px 12px 24px;
    }

    .season-hero {
        flex-direction: column;
        align-items: center;
        padding: 18px;
    }

    .season-summary {
        width: 100%;
        padding-right: 0;
    }

    .season-eyebrow,
    .season-summary h1 {
        text-align: center;
    }

    .season-meta-row,
    .season-actions {
        justify-content: center;
    }

    .season-section-heading {
        align-items: flex-start;
        flex-direction: column;
    }
}
</style>
