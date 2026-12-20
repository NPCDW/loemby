<template>
    <el-scrollbar class="page-shell series-page">
        <el-skeleton :loading="serieInfoLoading" animated>
            <template #template>
                <section class="series-hero series-hero-skeleton">
                    <el-skeleton-item variant="image" class="series-cover-skeleton" />
                    <div class="series-summary-skeleton">
                        <el-skeleton-item variant="text" style="width: 120px; height: 14px;" />
                        <el-skeleton-item variant="h1" style="width: 62%; height: 42px; margin-top: 14px;" />
                        <div class="series-meta-skeleton">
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
            <section v-if="currentSeries" class="series-hero">
                <div class="series-cover-wrap loe-cover-img">
                    <img
                        v-lazy="useImage().getImageUrl(embyServerId + ':cover:' + currentSeries.Id)"
                        class="series-cover"
                        :alt="currentSeries.Name" />
                    <span v-if="currentSeries.UserData?.Played" class="series-completed-badge" aria-label="已播放">
                        <el-icon color="#67C23A" :size="22"><i-ep-CircleCheckFilled /></el-icon>
                    </span>
                </div>
                <div class="series-summary">
                    <h1>{{ currentSeries.Name }}</h1>
                    <div class="series-meta-row">
                        <el-tag v-if="seriesYear" round disable-transitions type="info">{{ seriesYear }}</el-tag>
                        <el-tag round disable-transitions>{{ seasonsList.length }} 季</el-tag>
                        <el-tag round disable-transitions type="info">{{ episodesTotal }} 集</el-tag>
                        <el-tag v-if="currentSeries.UserData?.UnplayedItemCount" round disable-transitions type="warning">{{ currentSeries.UserData.UnplayedItemCount }} 集未播放</el-tag>
                    </div>
                    <div v-if="currentSeries.Overview" class="series-overview">
                        {{ currentSeries.Overview }}
                    </div>
                    <div v-else class="series-overview series-overview-empty">暂无简介</div>
                    <div class="series-actions">
                        <el-button class="series-action-button" :disabled="playedLoading[currentSeries.Id] || !currentSeries.UserData" @click="played(currentSeries)">
                            <el-icon color="#67C23A" :size="18" :class="playedLoading[currentSeries.Id] ? 'is-loading' : ''" v-if="currentSeries.UserData?.Played"><i-ep-CircleCheckFilled /></el-icon>
                            <el-icon :size="18" :class="playedLoading[currentSeries.Id] ? 'is-loading' : ''" v-else><i-ep-CircleCheck /></el-icon>
                            <span>{{ currentSeries.UserData?.Played ? '取消已播放' : '标记已播放' }}</span>
                        </el-button>
                        <el-button class="series-action-button" :disabled="starLoading[currentSeries.Id] || !currentSeries.UserData" @click="star(currentSeries)">
                            <el-icon color="#E6A23C" :size="18" :class="starLoading[currentSeries.Id] ? 'is-loading' : ''" v-if="currentSeries.UserData?.IsFavorite"><i-ep-StarFilled /></el-icon>
                            <el-icon :size="18" :class="starLoading[currentSeries.Id] ? 'is-loading' : ''" v-else><i-ep-Star /></el-icon>
                            <span>{{ currentSeries.UserData?.IsFavorite ? '取消收藏' : '收藏' }}</span>
                        </el-button>
                    </div>
                </div>
            </section>
        </el-skeleton>

        <section class="series-seasons-section">
            <div class="series-section-heading">
                <div>
                    <span class="section-mark"></span>
                    <h2>季</h2>
                    <el-tag v-if="!seasonsLoading" round disable-transitions class="section-count">{{ seasonsList.length }}</el-tag>
                </div>
                <span class="section-caption">选择一季查看详情与剧集</span>
            </div>
            <el-skeleton :loading="seasonsLoading" animated>
                <template #template>
                    <div class="series-season-grid">
                        <div v-for="i in 5" :key="i" class="series-season-skeleton">
                            <el-skeleton-item variant="image" class="series-season-cover-skeleton" />
                            <el-skeleton-item variant="text" style="width: 90px; height: 16px; margin-top: 8px;" />
                        </div>
                    </div>
                </template>
                <div v-if="seasonsList.length" class="series-season-grid">
                    <button v-for="season in seasonsList" :key="season.Id" type="button" class="series-season-card" @click="gotoSeason(season)">
                        <span class="series-season-cover-wrap loe-cover-img">
                            <img v-lazy="useImage().getImageUrl(embyServerId + ':cover:' + season.Id)" class="series-season-cover" :alt="season.Name" />
                            <span v-if="season.UserData?.Played" class="media-completed-badge" aria-label="已播放">
                                <el-icon color="#67C23A" :size="20"><i-ep-CircleCheckFilled /></el-icon>
                            </span>
                        </span>
                        <span class="series-season-title">{{ season.IndexNumber === undefined ? season.Name : 'S' + season.IndexNumber + ' ' + season.Name }}</span>
                    </button>
                </div>
                <el-empty v-else-if="!seasonsLoading" description="暂无季信息" />
            </el-skeleton>
        </section>

        <section class="series-episodes-section">
            <div class="series-section-heading">
                <div>
                    <span class="section-mark"></span>
                    <h2>剧集</h2>
                    <el-tag v-if="episodesTotal" round disable-transitions class="section-count">{{ episodesTotal }}</el-tag>
                </div>
                <span class="section-caption">按顺序浏览整部剧的剧集</span>
            </div>
            <el-skeleton :loading="episodesLoading" animated>
                <template #template>
                    <div class="series-episode-grid">
                        <el-card v-for="i in 12" :key="i" class="series-episode-skeleton">
                            <el-skeleton-item variant="text" style="width: 76%; height: 20px;" />
                            <el-skeleton-item variant="text" style="width: 48%; height: 15px; margin-top: 18px;" />
                            <div class="series-card-skeleton-footer">
                                <el-skeleton-item variant="circle" style="width: 24px; height: 24px;" />
                                <el-skeleton-item variant="button" style="width: 70px; height: 32px;" />
                            </div>
                        </el-card>
                    </div>
                </template>
                <div v-if="episodesList.length" class="series-episode-grid">
                    <ItemCard v-for="episodeItem in episodesList" :key="episodeItem.Id" :item="episodeItem" :embyServerId="embyServerId" />
                </div>
                <el-empty v-else-if="!episodesLoading" description="暂无剧集" />
            </el-skeleton>
            <el-pagination
                v-if="episodesTotal > episodesPageSize"
                class="series-pagination"
                v-model:current-page="episodesCurrentPage"
                v-model:page-size="episodesPageSize"
                layout="total, prev, pager, next, jumper"
                :total="episodesTotal"
                @current-change="handleEpisodesPageChange" />
        </section>

        <section v-if="currentSeries?.ProviderIds && Object.keys(currentSeries.ProviderIds).length" class="series-provider-section media-provider-card">
            <div class="media-provider-card-title">
                <span class="media-provider-card-mark"></span>
                <span>外部标签</span>
            </div>
            <div class="media-provider-tags">
                <el-tag v-for="(value, key) in currentSeries.ProviderIds" :key="key" disable-transitions class="media-provider-tag">
                    <span class="media-provider-key">{{ key }}</span>
                    <span class="media-provider-sep">:</span>
                    <span class="media-provider-value">{{ value }}</span>
                </el-tag>
            </div>
        </section>

        <section v-if="currentSeries?.ExternalUrls?.length" class="series-links-section">
            <div class="series-section-heading">
                <div>
                    <span class="section-mark"></span>
                    <h2>外部链接</h2>
                </div>
                <span class="section-caption">来自媒体服务器的外部信息</span>
            </div>
            <div class="series-links">
                <el-tooltip v-for="externalUrl in currentSeries.ExternalUrls" :key="externalUrl.Url" :content="externalUrl.Url" placement="bottom" effect="light">
                    <button type="button" class="series-external-link" @click="invokeApi.open_url(externalUrl.Url)">
                        <svg-icon v-if="externalUrl.Url.indexOf('imdb.com') !== -1" name="imdb" class="series-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('themoviedb.org') !== -1" name="tmdb" class="series-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('thetvdb.com') !== -1" name="tvdb" class="series-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('trakt.tv') !== -1" name="trakt" class="series-external-icon" />
                        <svg-icon v-else-if="externalUrl.Url.indexOf('myanimelist.net') !== -1" name="myanimelist" class="series-external-icon" />
                        <img v-else-if="externalUrl.Url.indexOf('anidb.net') !== -1" src="../../icons/anidb.png" class="series-external-icon" />
                        <i-ep-Link v-else class="series-external-icon" />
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
import embyApi, { EmbyPageList, EpisodeItem, SeasonItem, SeriesItem, UserData } from '../../api/embyApi'
import ItemCard from '../../components/ItemCard.vue'
import invokeApi from '../../api/invokeApi'
import { useImage } from '../../store/image'
import { isPageRequestCancelled } from '../../util/pageRequestScope'

const route = useRoute()
const router = useRouter()
const embyServerId = String(route.params.embyId)
const seriesId = String(route.params.serieId)

const currentSeries = ref<SeriesItem>()
const serieInfoLoading = ref(true)
const seasonsLoading = ref(true)
const seasonsList = ref<SeasonItem[]>([])
const episodesLoading = ref(true)
const episodesList = ref<EpisodeItem[]>([])
const episodesCurrentPage = ref(1)
const episodesPageSize = ref(12)
const episodesTotal = ref(0)
const starLoading = ref<Record<string, boolean>>({})
const playedLoading = ref<Record<string, boolean>>({})

const seriesYear = computed(() => {
    if (!currentSeries.value?.ProductionYear) return ''
    const endYear = currentSeries.value.EndDate?.substring(0, 4)
    return endYear && endYear !== String(currentSeries.value.ProductionYear)
        ? currentSeries.value.ProductionYear + '–' + endYear
        : String(currentSeries.value.ProductionYear)
})

function gotoSeason(season: SeasonItem) {
    router.push('/nav/emby/' + embyServerId + '/seasons/' + season.Id)
}

function star(item: SeriesItem) {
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

function played(item: SeriesItem) {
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

async function getSerieInfo() {
    serieInfoLoading.value = true
    return embyApi.items(embyServerId, seriesId).then(response => {
        const series: SeriesItem = JSON.parse(response)
        currentSeries.value = series
        useImage().loadCover(embyServerId, series)
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('更新当前剧集信息失败' + error)
    }).finally(() => serieInfoLoading.value = false)
}

async function getSeasons() {
    seasonsLoading.value = true
    return embyApi.seasons(embyServerId, seriesId).then(response => {
        const json: EmbyPageList<SeasonItem> = JSON.parse(response)
        seasonsList.value = json.Items
        json.Items.forEach(item => useImage().loadCover(embyServerId, item))
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('获取季失败' + error)
    }).finally(() => seasonsLoading.value = false)
}

async function getEpisodes(page = episodesCurrentPage.value) {
    episodesLoading.value = true
    episodesCurrentPage.value = page
    return embyApi.episodes(embyServerId, seriesId, '', (page - 1) * episodesPageSize.value, episodesPageSize.value).then(response => {
        const json: EmbyPageList<EpisodeItem> = JSON.parse(response)
        episodesList.value = json.Items
        episodesTotal.value = json.TotalRecordCount
    }).catch(error => {
        if (!isPageRequestCancelled(error)) ElMessage.error('获取剧集失败' + error)
    }).finally(() => episodesLoading.value = false)
}

function handleEpisodesPageChange(page: number) {
    getEpisodes(page)
}

getSerieInfo()
getSeasons()
getEpisodes(1)
</script>

<style scoped>
.series-page {
    height: 100%;
    padding: 18px 24px 36px;
    box-sizing: border-box;
}

.series-hero,
.series-links-section,
.series-seasons-section,
.series-episodes-section {
    width: 100%;
    max-width: var(--page-content-max-width);
    box-sizing: border-box;
    margin: 0 auto 22px;
}

.series-hero {
    display: flex;
    gap: 28px;
    padding: 24px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 14px;
    background: linear-gradient(135deg, rgba(64, 158, 255, 0.12), rgba(29, 29, 29, 0.4) 42%, var(--el-bg-color-overlay, #1d1d1d));
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.16);
}

.series-cover-wrap {
    position: relative;
    flex: 0 0 220px;
    width: 220px;
    height: 310px;
    align-self: flex-start;
    overflow: visible;
}

.series-cover {
    width: 220px;
    height: 310px;
    object-fit: cover;
    border-radius: 10px;
    background: var(--el-fill-color-light, #262727);
}

.series-completed-badge {
    position: absolute;
    display: flex;
    align-items: center;
    justify-content: center;
}

.series-completed-badge {
    top: 10px;
    right: 10px;
    width: 28px;
    height: 28px;
}

.series-summary {
    min-width: 0;
    flex: 1;
    padding: 3px 8px 0 0;
}

.series-eyebrow {
    margin-top: 22px;
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
    letter-spacing: 0.18em;
}

.series-summary h1 {
    margin: 8px 0 16px;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: clamp(26px, 3vw, 38px);
    line-height: 1.2;
}

.series-meta-row,
.series-actions,
.series-links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 9px;
}

.series-overview {
    margin: 22px 0;
    color: var(--el-text-color-regular, #cfd3dc);
    font-size: 14px;
    line-height: 1.8;
    white-space: pre-line;
}

.series-overview-empty {
    color: var(--el-text-color-secondary, #909399);
}

.series-action-button {
    border-color: var(--el-border-color-extra-light, #2b2b2c);
    background: transparent;
    color: var(--el-text-color-regular, #cfd3dc);
}

.series-action-button:hover {
    border-color: var(--el-color-primary-light-5, #3375b9);
    color: var(--el-color-primary, #409eff);
    background: var(--el-color-primary-light-9, #18222c);
}

.section-caption {
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
}

.section-count {
    background: var(--el-fill-color-light, #262727);
    border-color: var(--el-border-color-extra-light, #2b2b2c);
}

.series-provider-section {
    max-width: var(--page-content-max-width);
    margin: 0 auto 22px;
}

.series-links-section,
.series-seasons-section,
.series-episodes-section {
    padding: 19px 22px 22px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 12px;
    background: var(--el-bg-color-overlay, #1d1d1d);
}

.series-section-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 16px;
}

.series-section-heading > div {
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

.series-section-heading h2 {
    margin: 0;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: 17px;
}

.section-count {
    color: var(--el-text-color-secondary, #909399);
}

.series-external-link {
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

.series-external-link:hover {
    border-color: var(--el-color-primary-light-5, #3375b9);
    color: var(--el-color-primary, #409eff);
    transform: translateY(-2px);
}

.series-external-icon {
    width: 34px;
    height: 34px;
}

.series-external-link span {
    overflow: hidden;
    max-width: 78px;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 11px;
}

.series-season-grid {
    display: flex;
    flex-wrap: wrap;
    margin: -5px;
}

.series-episode-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
}

.series-season-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 145px;
    margin: 5px;
    padding: 8px 10px;
    gap: 8px;
    border: 0;
    color: var(--el-text-color-regular, #cfd3dc);
    background: transparent;
    font: inherit;
    cursor: pointer;
    transition: color 0.2s ease, transform 0.2s ease;
}

.series-season-card:hover {
    color: var(--el-color-primary, #409eff);
    transform: translateY(-2px);
}

.series-season-cover-wrap {
    position: relative;
    width: 115px;
    height: 160px;
    overflow: hidden;
    border-radius: 8px;
}

.series-season-cover {
    width: 115px;
    height: 160px;
    object-fit: cover;
    border-radius: 8px;
    background: var(--el-fill-color-light, #262727);
}

.series-season-title {
    display: block;
    width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
    font-size: 13px;
}

.series-episode-skeleton {
    box-sizing: border-box;
    background: var(--el-bg-color-overlay, #1d1e1f);
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    box-shadow: none;
}

.series-episode-skeleton {
    width: 293px;
    min-height: 142px;
    padding: 18px;
}

.series-episode-grid .series-episode-skeleton {
    margin: 0;
}

.series-season-skeleton {
    display: flex;
    width: 145px;
    margin: 5px;
    padding: 8px 10px;
    flex-direction: column;
    align-items: center;
    background: transparent;
    border: 0;
    box-shadow: none;
}

.series-season-cover-skeleton {
    width: 115px;
    height: 160px;
    border-radius: 8px;
}

.series-card-skeleton-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 25px;
}

.series-pagination {
    display: flex;
    justify-content: center;
    margin-top: 18px;
}

.series-hero-skeleton {
    min-height: 358px;
}

.series-cover-skeleton {
    flex: 0 0 220px;
    width: 220px;
    height: 310px;
    border-radius: 10px;
}

.series-summary-skeleton {
    flex: 1;
    padding-top: 8px;
}

.series-meta-skeleton {
    display: flex;
    gap: 9px;
    margin-top: 20px;
}

@media (max-width: 720px) {
    .series-page {
        padding: 12px 12px 24px;
    }

    .series-hero {
        flex-direction: column;
        align-items: center;
        padding: 18px;
    }

    .series-summary {
        width: 100%;
        padding-right: 0;
    }

    .series-eyebrow,
    .series-summary h1 {
        text-align: center;
    }

    .series-meta-row,
    .series-actions {
        justify-content: center;
    }

    .series-section-heading {
        align-items: flex-start;
        flex-direction: column;
    }
}
</style>
