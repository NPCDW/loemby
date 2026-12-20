<template>
    <div class="page-shell">
        <div class="page-content" style="padding: 10px 0; display: flex;">
            <el-button type="primary" @click="gotoMediaLibrary" style="flex: none; margin-right: 5px;"><i-ep-Film /> 媒体库</el-button>
            <el-input v-model="search_str" autofocus @keyup.enter="search" style="flex: auto;">
                <template #append>
                    <el-button type="primary" @click="search"><el-icon><i-ep-Search /></el-icon></el-button>
                </template>
            </el-input>
        </div>

        <el-tabs v-model="activePane" @tab-change="handlePaneChange" class="page-content" style="height: calc(100vh - 82px);">
            <el-tab-pane label="继续观看" name="ContinuePlay">
                <el-scrollbar style="height: calc(100vh - 137px);">
                    <el-skeleton :loading="episodesLoading" animated>
                        <template #template>
                            <div class="episode-grid">
                                <div class="episode-card skeleton-episode-card" v-for="i in 6" :key="i">
                                    <div class="episode-cover">
                                        <el-skeleton-item variant="image" style="width: 100%; height: 100%;" />
                                    </div>
                                    <div class="episode-info">
                                        <div class="episode-content">
                                            <div class="episode-title">
                                                <el-skeleton-item variant="text" style="width: 60%" />
                                            </div>
                                            <div class="episode-number">
                                                <el-skeleton-item variant="text" style="width: 85%" />
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </template>
                        <div class="episode-grid">
                            <div class="episode-card" v-for="episodeItem in episodesList" :key="episodeItem.Id">
                                <div class="episode-cover">
                                    <template v-if="episodeItem.Type == 'Episode'">
                                        <img v-if="useImage().images[embyServerId + ':parent-cover:' + episodeItem.Id]" v-lazy="useImage().getImageUrl(embyServerId + ':parent-cover:' + episodeItem.Id)" />
                                    </template>
                                    <template v-else>
                                        <img v-if="useImage().images[embyServerId + ':cover:' + episodeItem.Id]" v-lazy="useImage().getImageUrl(embyServerId + ':cover:' + episodeItem.Id)" />
                                    </template>
                                </div>
                                <div class="episode-info">
                                    <div class="background-pattern">
                                        <img v-if="useImage().images[embyServerId + ':cover:' + episodeItem.Id]" v-lazy="useImage().getImageUrl(embyServerId + ':cover:' + episodeItem.Id)" style="width: 100%;height: 100%;object-fit: cover" />
                                    </div>
                                    <div class="episode-content">
                                        <div>
                                            <template v-if="episodeItem.Type == 'Episode'">
                                                <el-link :underline="false" @click="gotoSeries(episodeItem.SeriesId)" style="display: block;">
                                                    <div class="episode-title">{{ episodeItem.SeriesName }}</div>
                                                </el-link>
                                                <el-link :underline="false" @click="gotoEpisodes(episodeItem.Id)" style="display: block;">
                                                    <div class="episode-number">{{ 'S' + (episodeItem.ParentIndexNumber || '-') + 'E' + (episodeItem.IndexNumber || '-') + '. ' + episodeItem.Name }}</div>
                                                </el-link>
                                            </template>
                                            <template v-else>
                                                <el-link :underline="false" @click="episodeItem.Type == 'Season' ? gotoSeason(episodeItem.Id) : gotoEpisodes(episodeItem.Id)" style="display: block;">
                                                    <div class="episode-title">{{ episodeItem.Name }}</div>
                                                </el-link>
                                            </template>
                                        </div>
                                        <div class="episode-duration">
                                            <el-progress style="width: 80%;" :percentage="episodeItem.UserData?.Played ? 100 : episodeItem.UserData?.PlayedPercentage" :format="(percentage: number) => Math.trunc(percentage) + '%'" />
                                            <el-button type="primary" @click="episodeItem.Type == 'Season' ? gotoSeason(episodeItem.Id) : gotoEpisodes(episodeItem.Id)">Go</el-button>
                                            <template v-if="canHideFromResume">
                                                <template v-if="deletedContinuePlayList.indexOf(episodeItem.Id) == -1">
                                                    <el-button plain type="danger" :loading="deleteContinuePlayLoading[episodeItem.Id]" @click="deleteContinuePlay(episodeItem.Id, true)"><i-ep-Delete /></el-button>
                                                </template>
                                                <template v-else>
                                                    <el-button type="danger" :loading="deleteContinuePlayLoading[episodeItem.Id]" @click="deleteContinuePlay(episodeItem.Id, false)">撤销</el-button>
                                                </template>
                                            </template>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                        <div style="display: flex;justify-content: center; margin-top: 10px;">
                            <el-empty v-if="episodesList && episodesList.length == 0" :image-size="200" description="" />
                        </div>
                    </el-skeleton>
                    <el-pagination
                        v-model:current-page="episodesCurrentPage"
                        v-model:page-size="episodesPageSize"
                        layout="total, prev, pager, next, jumper"
                        :total="episodesTotal"
                        @current-change="handleContinuePlayPageChange"
                        hide-on-single-page
                    />
                </el-scrollbar>
            </el-tab-pane>
            <el-tab-pane label="收藏" name="Favorite">
                <el-scrollbar class="home-favorite-scroll" style="height: auto; max-height: calc(100vh - 137px);">
                    <section class="home-detail-section">
                        <div class="home-detail-heading">
                            <div class="home-detail-title">
                                <span class="section-mark"></span>
                                <h2>收藏</h2>
                                <el-tag v-if="favoriteTotal" round disable-transitions class="home-detail-count">{{ favoriteTotal }}</el-tag>
                            </div>
                            <span class="home-detail-caption">收藏的剧集与剧目</span>
                        </div>
                        <el-skeleton :loading="favoriteLoading" animated>
                            <template #template>
                                <div class="home-favorite-grid">
                                    <el-card class="favorite-skeleton-card" v-for="i in 12" :key="i">
                                        <h2><el-skeleton-item variant="text" style="width: 55%;" /></h2>
                                        <div style="margin: 10px 0;"><el-skeleton-item variant="text" style="width: 80%;" /></div>
                                        <div style="margin: 10px 0;"><el-skeleton-item variant="text" style="width: 40%;" /></div>
                                        <div style="display: flex; justify-content: space-between; align-items: center;">
                                            <el-skeleton-item variant="circle" style="width: 24px; height: 24px;" />
                                            <el-skeleton-item variant="button" style="width: 70px; height: 32px;" />
                                        </div>
                                    </el-card>
                                </div>
                            </template>
                            <div v-if="favoriteList.length" class="home-favorite-grid">
                                <ItemCard v-for="favoriteItem in favoriteList" :key="favoriteItem.Id" :item="favoriteItem" :embyServerId="embyServerId" :show-series-name="true" />
                            </div>
                            <el-empty v-else-if="!favoriteLoading" description="暂无收藏" />
                        </el-skeleton>
                        <el-pagination
                            v-if="favoriteTotal > favoritePageSize"
                            class="home-detail-pagination"
                            v-model:current-page="favoriteCurrentPage"
                            v-model:page-size="favoritePageSize"
                            layout="total, prev, pager, next, jumper"
                            :total="favoriteTotal"
                            @current-change="handleFavoritePageChange" />
                    </section>
                </el-scrollbar>
            </el-tab-pane>
            <el-tab-pane label="统计" name="MediaLibraryCount">
                <section class="home-detail-section home-statistics-section">
                    <div class="home-detail-heading">
                        <div class="home-detail-title">
                            <span class="section-mark"></span>
                            <h2>媒体库统计</h2>
                        </div>
                        <span class="home-detail-caption">当前服务器中的媒体数量</span>
                    </div>
                    <div class="home-count-grid">
                        <div class="home-count-card">
                            <span class="home-count-label">电影</span>
                            <el-icon v-if="mediaLibraryCountLoading" class="is-loading"><i-ep-Loading /></el-icon>
                            <strong v-else>{{ mediaLibraryCount ? mediaLibraryCount.MovieCount.toLocaleString() : '—' }}</strong>
                        </div>
                        <div class="home-count-card">
                            <span class="home-count-label">剧</span>
                            <el-icon v-if="mediaLibraryCountLoading" class="is-loading"><i-ep-Loading /></el-icon>
                            <strong v-else>{{ mediaLibraryCount ? mediaLibraryCount.SeriesCount.toLocaleString() : '—' }}</strong>
                        </div>
                        <div class="home-count-card">
                            <span class="home-count-label">剧集</span>
                            <el-icon v-if="mediaLibraryCountLoading" class="is-loading"><i-ep-Loading /></el-icon>
                            <strong v-else>{{ mediaLibraryCount ? mediaLibraryCount.EpisodeCount.toLocaleString() : '—' }}</strong>
                        </div>
                    </div>
                </section>
            </el-tab-pane>
        </el-tabs>
    </div>
</template>

<script lang="ts" setup>
import { onMounted, onUnmounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router'
import embyApi, { EmbyPageList, EpisodeItem, SearchItem, MediaLibraryCount } from '../../api/embyApi';
import { ElMessage } from 'element-plus';
import ItemCard from '../../components/ItemCard.vue';
import { useImage } from '../../store/image';
import { getMediaServerType, useEmbyServer } from '../../store/db/embyServer';
import { useEventBus } from '../../store/eventBus';
import { isPageRequestCancelled } from '../../util/pageRequestScope';

const router = useRouter()
const route = useRoute()

const embyServerId = <string>route.params.embyId
const canHideFromResume = ref(false)
let resumeCapabilityRequest = 0
function refreshResumeCapability({id}: {id?: string} = {}) {
    if (id && id !== embyServerId) return
    canHideFromResume.value = false
    const request = ++resumeCapabilityRequest
    return useEmbyServer().getEmbyServer(embyServerId).then(server => {
        if (request === resumeCapabilityRequest) {
            canHideFromResume.value = !!server && getMediaServerType(server.server_type) === 'Emby'
        }
    }).catch(e => {
        if (request === resumeCapabilityRequest) {
            canHideFromResume.value = false
            ElMessage.error('获取服务器配置失败' + e)
        }
    })
}
refreshResumeCapability()
onMounted(() => useEventBus().on('EmbyServerChanged', refreshResumeCapability))
onUnmounted(() => useEventBus().remove('EmbyServerChanged', refreshResumeCapability))

const search_str = ref('')
const search = async () => {
    router.push('/nav/emby/' + embyServerId + '/search?search=' + encodeURIComponent(search_str.value))
}

const episodesLoading = ref(false)
const episodesList = ref<EpisodeItem[]>([])
const episodesCurrentPage = ref(1)
const episodesPageSize = ref(12)
const episodesTotal = ref(0)
const deletedContinuePlayList = ref<string[]>([])
const handleContinuePlayPageChange = (val: number) => {
    episodesCurrentPage.value = val
    getContinuePlayList(val, episodesPageSize.value)
}

function getContinuePlayList(currentPage: number, pageSize: number) {
    episodesLoading.value = true
    episodesCurrentPage.value = currentPage
    episodesPageSize.value = pageSize
    return embyApi.getContinuePlayList(embyServerId, (currentPage - 1) * pageSize, pageSize).then(async response => {
        let json: EmbyPageList<EpisodeItem> = JSON.parse(response);
        episodesList.value = json.Items
        episodesTotal.value = json.TotalRecordCount
        for (let item of episodesList.value) {
            useImage().loadCover(embyServerId, item)
            if (item.Type == 'Episode') {
                useImage().loadParentCover(embyServerId, item)
            }
        }
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => episodesLoading.value = false)
}

function gotoEpisodes(episodesId: string) {
    router.push('/nav/emby/' + embyServerId + '/episodes/' + episodesId)
}
function gotoSeries(seriesId: string) {
    router.push('/nav/emby/' + embyServerId + '/series/' + seriesId)
}
function gotoSeason(seasonId: string) {
    router.push('/nav/emby/' + embyServerId + '/seasons/' + seasonId)
}
function gotoMediaLibrary() {
    router.push('/nav/emby/' + embyServerId + '/mediaLibrary')
}

const deleteContinuePlayLoading = ref<{[key: string]: boolean}>({})
function deleteContinuePlay(episodesId: string, hide: boolean) {
    if (!canHideFromResume.value) return
    deleteContinuePlayLoading.value[episodesId] = true
    return embyApi.hideFromResume(embyServerId, episodesId, hide).then(async () => {
        if (hide) {
            deletedContinuePlayList.value.push(episodesId)
        } else {
            deletedContinuePlayList.value.splice(deletedContinuePlayList.value.indexOf(episodesId), 1)
        }
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => deleteContinuePlayLoading.value[episodesId] = false)
}

const favoriteLoading = ref(false)
const favoriteList = ref<SearchItem[]>([])
const favoriteCurrentPage = ref(1)
const favoritePageSize = ref(6)
const favoriteTotal = ref(0)
const handleFavoritePageChange = (val: number) => {
    favoriteCurrentPage.value = val
    getFavoriteList(val, favoritePageSize.value)
}

function getFavoriteList(currentPage: number, pageSize: number) {
    favoriteLoading.value = true
    favoriteCurrentPage.value = currentPage
    favoritePageSize.value = pageSize
    return embyApi.getFavoriteList(embyServerId, (currentPage - 1) * pageSize, pageSize).then(async response => {
        let json: EmbyPageList<SearchItem> = JSON.parse(response);
        favoriteList.value = json.Items
        favoriteTotal.value = json.TotalRecordCount
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => favoriteLoading.value = false)
}

const mediaLibraryCountLoading = ref(false)
const mediaLibraryCount = ref<MediaLibraryCount>()
function getMediaLibraryCount() {
    mediaLibraryCountLoading.value = true
    return embyApi.count(embyServerId).then(async response => {
        let json: MediaLibraryCount = JSON.parse(response);
        mediaLibraryCount.value = json
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => mediaLibraryCountLoading.value = false)
}

const activePane = ref('ContinuePlay')
function handlePaneChange() {
    if (activePane.value == 'ContinuePlay') {
        episodesList.value = []
        episodesCurrentPage.value = 1
        episodesPageSize.value = 6
        episodesTotal.value = 0
        deletedContinuePlayList.value = []
        getContinuePlayList(episodesCurrentPage.value, episodesPageSize.value)
    } else if (activePane.value == 'Favorite') {
        favoriteList.value = []
        favoriteCurrentPage.value = 1
        favoritePageSize.value = 12
        favoriteTotal.value = 0
        getFavoriteList(favoriteCurrentPage.value, favoritePageSize.value)
    } else if (activePane.value == 'MediaLibraryCount') {
        mediaLibraryCount.value = undefined
        getMediaLibraryCount()
    }
}
handlePaneChange()
</script>

<style scoped>
.el-scrollbar {
  height: 100%;
}

.episode-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(350px, 1fr));
    gap: 25px;
}

.episode-card {
    display: flex;
    height: 180px;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 10px 20px rgba(0, 0, 0, 0.5);
}

.episode-cover {
    flex: 0 0 120px;
    height: 100%;
    overflow: hidden;
}

.episode-cover img {
    border-radius: 10px;
    width: 100%;
    height: 100%;
    /* object-fit: cover; */
}

.episode-info {
    flex: 1;
    padding: 20px;
    position: relative;
    overflow: hidden;
}

.background-pattern {
    position: absolute;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
    opacity: 0.45;
    background-size: cover;
    background-position: center;
    /* 添加从左到右的透明度渐变 */
    mask-image: linear-gradient(to left, 
        rgba(0,0,0,0.8) 0%, 
        rgba(0,0,0,0.5) 30%, 
        rgba(0,0,0,0.2) 70%, 
        rgba(0,0,0,0) 100%);
    -webkit-mask-image: linear-gradient(to left, 
        rgba(0,0,0,0.8) 0%, 
        rgba(0,0,0,0.5) 30%, 
        rgba(0,0,0,0.2) 70%, 
        rgba(0,0,0,0) 100%);
}

.episode-content {
    position: relative;
    z-index: 2;
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
}

.episode-title {
    font-size: 18px;
    font-weight: 600;
    margin-bottom: 5px;
    line-height: 1.3;
    text-shadow: 0 2px 4px rgba(0, 0, 0, 0.5);
}

.episode-number {
    font-size: 14px;
    color: rgba(255, 255, 255, 0.9);
    margin-bottom: 15px;
    font-weight: 400;
}

.episode-duration {
    display: flex;
    align-items: center;
    margin-top: auto;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.85);
}

/* 继续观看骨架卡片：完全对齐 .episode-card 尺寸/圆角，封面占满 120px 宽 */
.skeleton-episode-card {
    align-items: stretch;
}

.skeleton-episode-card .episode-cover :deep(.el-skeleton__item) {
    border-radius: 10px;
}

.skeleton-episode-card .episode-content {
    justify-content: flex-start;
    gap: 10px;
}

/* 收藏骨架卡片：尺寸与配色已由 style.css 的 .favorite-skeleton-card 统一提供 */
.favorite-skeleton-card h2 {
    margin-top: 0;
    margin-bottom: 0;
}

.el-skeleton .favorite-skeleton-card {
    margin: 0;
}

.home-detail-section {
    box-sizing: border-box;
    width: 100%;
    max-width: var(--page-content-max-width);
    margin: 8px auto 18px;
    padding: 19px 22px 22px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 12px;
    background: var(--el-bg-color-overlay, #1d1d1d);
}

.home-favorite-scroll :deep(.el-scrollbar__wrap) {
    height: auto;
    max-height: inherit;
}

.home-detail-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 16px;
}

.home-detail-title {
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

.home-detail-heading h2 {
    margin: 0;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: 17px;
}

.home-detail-caption {
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
}

.home-detail-count {
    color: var(--el-text-color-secondary, #909399);
    background: var(--el-fill-color-light, #262727);
    border-color: var(--el-border-color-extra-light, #2b2b2c);
}

.home-favorite-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
}

.home-favorite-grid :deep(.item-card) {
    margin: 0;
}

.home-favorite-grid :deep(.favorite-skeleton-card) {
    box-sizing: border-box;
    width: 293px;
    min-height: 142px;
    margin: 0;
}

.home-detail-pagination {
    display: flex;
    justify-content: center;
    margin-top: 18px;
}

.home-count-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
}

.home-count-card {
    display: flex;
    min-height: 82px;
    box-sizing: border-box;
    flex-direction: column;
    justify-content: center;
    gap: 7px;
    padding: 14px 16px;
    border: 1px solid var(--el-border-color-extra-light, #2b2b2c);
    border-radius: 9px;
    background: var(--el-fill-color-light, #262727);
}

.home-count-label {
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
}

.home-count-card strong {
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: 22px;
    font-weight: 600;
    line-height: 1.1;
}

.home-count-card .el-icon {
    color: var(--el-color-primary, #409eff);
}

@media (max-width: 720px) {
    .home-detail-section {
        padding: 16px;
    }

    .home-detail-heading {
        align-items: flex-start;
        flex-direction: column;
        gap: 7px;
    }

    .home-favorite-grid {
        justify-content: center;
    }

    .home-count-grid {
        grid-template-columns: 1fr;
    }
}
</style>
