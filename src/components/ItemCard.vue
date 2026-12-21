<template>
    <el-card class="item-card">
        <div v-if="showSeriesName && (item.Type == 'Episode' || item.Type == 'Season')">
            <el-link :underline="false" @click="gotoSeries((item as EpisodeItem | SeasonItem).SeriesId)" style="display: block;">
                <h2>{{ (item as EpisodeItem | SeasonItem).SeriesName }}</h2>
            </el-link>
        </div>
        <div>
            <el-link v-if="item.Type == 'Series'" :underline="false" @click="gotoSeries(item.Id)" style="display: block;">{{ item.Name }}</el-link>
            <el-link v-else-if="item.Type == 'Episode'" :underline="false" @click="gotoEpisodes(item.Id)" style="display: block;">
                {{ 'S' + ((item as EpisodeItem).ParentIndexNumber || '-') + 'E' + ((item as EpisodeItem).IndexNumber || '-') + '. ' + item.Name }}
            </el-link>
            <el-link v-else-if="item.Type == 'Season'" :underline="false" @click="gotoSeason(item as SeasonItem)" style="display: block;">
                {{ 'S' + ((item as SeasonItem).IndexNumber || '-') + '. ' + item.Name }}
            </el-link>
            <el-link v-else-if="item.Type == 'Movie'" :underline="false" @click="gotoEpisodes(item.Id)" style="display: block;">{{ item.Name }}</el-link>
        </div>
        <div style="margin: 10px 0;">
            <span v-if="item.Type == 'Series'">
                {{ item.ProductionYear + ((item as SeriesItem).EndDate && (item as SeriesItem).EndDate.substring(0, 4) != item.ProductionYear + '' ? '-' + (item as SeriesItem).EndDate.substring(0, 4) : '') }}
            </span>
            <span v-else-if="item.Type == 'Season'">
                {{ (item as SeasonItem).ProductionYear || '' }}
            </span>
            <span v-else-if="item.Type == 'Episode'" style="display: flex;justify-content: space-between;align-items: center;">
                <span>{{ (item as EpisodeItem).PremiereDate ? (item as EpisodeItem).PremiereDate.substring(0, 10) : '' }}</span>
                <span style="display: flex; flex-direction: column;">
                    <el-tag disable-transitions round type="info" v-for="(value, index) in mediaSourceTag[item.Id]" :key="item.Id + '-' + index">{{ value }}</el-tag>
                </span>
            </span>
            <span v-else-if="item.Type == 'Movie'" style="display: flex;justify-content: space-between;align-items: center;">
                <span>{{ item.ProductionYear }}</span>
                <span style="display: flex; flex-direction: column;">
                    <el-tag disable-transitions round type="info" v-for="(value, index) in mediaSourceTag[item.Id]" :key="item.Id + '-' + index">{{ value }}</el-tag>
                </span>
            </span>
        </div>
        <div style="display: flex;justify-content: space-between;">
            <span>
                <el-link :underline="false" v-if="item.UserData" :disabled="starLoading[item.Id]" @click="star(item)">
                    <el-icon color="#E6A23C" :size="24" :class="starLoading[item.Id] ? 'is-loading' : ''" v-if="item.UserData.IsFavorite"><i-ep-StarFilled /></el-icon>
                    <el-icon :size="24" :class="starLoading[item.Id] ? 'is-loading' : ''" v-else><i-ep-Star /></el-icon>
                </el-link>
                <el-link style="margin-left: 7px;" :underline="false" :disabled="playedLoading[item.Id]" v-if="item.UserData" @click="played(item)">
                    <el-icon color="#67C23A" :size="24" :class="playedLoading[item.Id] ? 'is-loading' : ''" v-if="item.UserData.Played"><i-ep-CircleCheckFilled /></el-icon>
                    <el-icon :size="24" :class="playedLoading[item.Id] ? 'is-loading' : ''" v-else><i-ep-CircleCheck /></el-icon>
                </el-link>
            </span>
            <span v-if="item.Type == 'Series'">
                <el-badge :value="item.UserData?.UnplayedItemCount" :max="999" :show-zero="false" type="primary" :badge-style="episodeBadgeStyle">
                    <el-button @click="gotoSeries(item.Id)" type="primary" plain>剧集</el-button>
                </el-badge>
            </span>
            <span v-if="item.Type == 'Season'">
                <el-badge :value="item.UserData?.UnplayedItemCount" :max="999" :show-zero="false" type="primary" :badge-style="episodeBadgeStyle">
                    <el-button @click="gotoSeason(item as SeasonItem)" type="primary" plain>剧集</el-button>
                </el-badge>
            </span>
        </div>
    </el-card>
</template>

<script lang="ts" setup>
import { ref } from 'vue';
import embyApi, { EpisodeItem, MediaSource, SearchItem, SeasonItem, SeriesItem, UserData } from '../api/embyApi';
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus';
import { isPageRequestCancelled } from '../util/pageRequestScope';
import { formatBytes } from '../util/str_util'
import { getResolutionFromMediaSources, getResolutionLevelFromMediaSources } from '../util/play_info_util'
import { useGlobalConfig } from '../store/db/globalConfig'

const router = useRouter()
const episodeBadgeStyle = {
    left: '100%',
    right: 'auto',
    transform: 'translate(-50%, -50%)',
}

const {item, embyServerId, showSeriesName} = defineProps<{
  item: SearchItem,
  embyServerId: string,
  showSeriesName?: boolean,
}>()

const mediaSourceTag = ref<{[key: string]: string[]}>({})
async function getTag(itemId: string, mediaSources?: MediaSource[]) {
    mediaSourceTag.value[itemId] = []
    if (!mediaSources?.length) {
        return
    }

    const policy = await useGlobalConfig().getGlobalConfigValue('play_version_auto_select_policy') || 'high-resolution'
    const sortedMediaSources = [...mediaSources]
    if (policy === 'high-bitrate') {
        sortedMediaSources.sort((a, b) => b.Size - a.Size)
    } else if (policy === 'high-resolution') {
        sortedMediaSources.sort((a, b) => {
            const resolutionDifference = getResolutionLevelFromMediaSources(b) - getResolutionLevelFromMediaSources(a)
            return resolutionDifference || b.Size - a.Size
        })
    }

    mediaSourceTag.value[itemId] = sortedMediaSources.map(mediaSource => {
        const size = formatBytes(mediaSource.Size) || '0 KB'
        const resolution = getResolutionFromMediaSources(mediaSource)
        return size + " | " + resolution
    })
}
getTag(item.Id, (item as EpisodeItem).MediaSources)

function gotoEpisodes(episodesId: string) {
    router.push('/nav/emby/' + embyServerId + '/episodes/' + episodesId)
}
function gotoSeries(seriesId: string) {
    router.push('/nav/emby/' + embyServerId + '/series/' + seriesId)
}
function gotoSeason(season: SeasonItem) {
    router.push('/nav/emby/' + embyServerId + '/seasons/' + season.Id)
}

const starLoading = ref<{[key: string]: boolean}>({})
function star(item: SearchItem) {
    if (!item.UserData) {
        return
    }
    starLoading.value[item.Id] = true
    const fun = item.UserData.IsFavorite
        ? embyApi.unstar(embyServerId, item.Id)
        : embyApi.star(embyServerId, item.Id)
    return fun.then(async response => {
        const json: UserData = JSON.parse(response);
        item.UserData!.IsFavorite = json.IsFavorite
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => starLoading.value[item.Id] = false)
}

const playedLoading = ref<{[key: string]: boolean}>({})
function played(item: SearchItem) {
    if (!item.UserData) {
        return
    }
    playedLoading.value[item.Id] = true
    const fun = item.UserData.Played
        ? embyApi.unplayed(embyServerId, item.Id)
        : embyApi.played(embyServerId, item.Id)
    return fun.then(async response => {
        const json: UserData = JSON.parse(response);
        item.UserData!.Played = json.Played
    }).catch(e => { if (!isPageRequestCancelled(e)) ElMessage.error(e) }).finally(() => playedLoading.value[item.Id] = false)
}
</script>

<style scoped>
/* 卡片配色与剧集详情页的 .eps-card 保持一致。 */
.item-card {
    width: 293px;
    background-color: var(--el-bg-color-overlay, #1d1e1f);
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    box-shadow: none;
}

h2 {
    margin-top: 0;
    margin-bottom: 0;
}
</style>
