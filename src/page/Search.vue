<template>
    <div class="search-page">
        <el-scrollbar ref="scrollbarRef" class="page-shell search-scroll" @scroll="handleScroll">
            <div class="page-content">
                <section class="search-hero">
                        <div class="search-section-title">
                            <span class="section-mark"></span>
                            <h2>聚合检索</h2>
                        </div>
                    <form class="search-form" @submit.prevent="search">
                        <div class="search-type-row">
                            <span class="search-type-label">检索范围</span>
                            <el-checkbox-group v-model="itemTypes" :disabled="searchLoading" aria-label="检索范围">
                                <el-checkbox-button value="Movie">电影</el-checkbox-button>
                                <el-checkbox-button value="Series">剧</el-checkbox-button>
                                <el-checkbox-button value="Episode">集</el-checkbox-button>
                            </el-checkbox-group>
                            <div v-if="submittedSearch" class="search-summary" role="status">
                                <span>已返回 {{ resultCount }} 条</span>
                                <span>{{ completedServers }} / {{ searchResults.length }} 台服务器已完成</span>
                            </div>
                        </div>
                        <div class="search-input-row">
                            <el-input v-model="searchText" autofocus clearable size="large" placeholder="输入名称，按 Enter 开始检索" aria-label="检索关键词" :disabled="searchLoading">
                                <template #prefix><el-icon><i-ep-Search /></el-icon></template>
                            </el-input>
                            <el-button type="primary" native-type="submit" size="large" :loading="searchLoading" :disabled="serversLoading || !enabledServers.length">
                                <el-icon v-if="!searchLoading"><i-ep-Search /></el-icon>
                                <span>{{ searchLoading ? '检索中' : '检索' }}</span>
                            </el-button>
                        </div>
                    </form>
                </section>

                <el-empty v-if="!submittedSearch" :image-size="110" :description="serversLoading ? '正在加载服务器…' : enabledServers.length ? '输入关键词开始检索' : '暂无可用服务器，请先添加或启用服务器'" />

                <el-collapse v-model="expandedServers" class="search-server-list">
                    <el-collapse-item v-for="entry in searchResults" :key="entry.embyServer.id" :name="entry.embyServer.id!" class="search-server-section">
                        <template #title>
                            <div class="search-section-title">
                                <span class="section-mark"></span>
                                <h2>{{ entry.embyServer.server_name }}</h2>
                                <el-tag v-if="entry.success" round disable-transitions class="section-count">{{ entry.result?.Items.length || 0 }}</el-tag>
                            </div>
                        </template>
                        <template #icon>
                            <span class="search-server-status" :class="entry.requestStatus ? 'is-searching' : !entry.success ? 'is-failed' : entry.result?.Items.length ? 'is-success' : 'is-empty'" role="status">
                                <el-icon v-if="entry.requestStatus" class="is-loading"><i-ep-Loading /></el-icon>
                                <el-icon v-else-if="!entry.success"><i-ep-WarningFilled /></el-icon>
                                <el-icon v-else-if="entry.result?.Items.length"><i-ep-SuccessFilled /></el-icon>
                                <span>{{ entry.requestStatus ? '检索中' : !entry.success ? '检索失败' : entry.result?.Items.length ? '检索完成' : '暂无结果' }}</span>
                                <el-icon class="search-server-arrow"><i-ep-ArrowDownBold /></el-icon>
                            </span>
                        </template>
                        <el-skeleton :loading="entry.requestStatus" animated>
                            <template #template>
                                <div class="search-result-grid">
                                    <div v-for="i in 3" :key="i" class="search-result-skeleton">
                                        <el-skeleton-item variant="text" style="width: 76%; height: 20px;" />
                                        <el-skeleton-item variant="text" style="width: 48%; height: 15px; margin-top: 18px;" />
                                        <div class="search-skeleton-footer">
                                            <el-skeleton-item variant="circle" style="width: 24px; height: 24px;" />
                                            <el-skeleton-item variant="button" style="width: 70px; height: 32px;" />
                                        </div>
                                    </div>
                                </div>
                            </template>
                            <div v-if="entry.success && entry.result?.Items.length" class="search-result-grid">
                                <ItemCard v-for="item in entry.result.Items" :key="item.Id" :item="item" :embyServerId="entry.embyServer.id!" :show-series-name="true" />
                            </div>
                            <el-empty v-else-if="entry.success" :image-size="90" description="该服务器暂无匹配结果" />
                            <div v-else class="search-error">
                                <el-text type="danger">{{ entry.message }}</el-text>
                                <el-button type="primary" plain @click="singleEmbySearch(entry.embyServer)">重试</el-button>
                            </div>
                        </el-skeleton>
                    </el-collapse-item>
                </el-collapse>
            </div>
        </el-scrollbar>
        <el-button v-if="showBackTop" circle class="search-back-top" aria-label="返回顶部" @click="scrollbarRef?.setScrollTop(0)"><i-ep-ArrowUpBold /></el-button>
    </div>
</template>

<script lang="ts" setup>
import { computed, ref } from 'vue'
import { ElMessage, type ScrollbarInstance } from 'element-plus'
import embyApi, { type EmbyPageList, type SearchItem } from '../api/embyApi'
import ItemCard from '../components/ItemCard.vue'
import { type EmbyServer, useEmbyServer } from '../store/db/embyServer'
import { isPageRequestCancelled } from '../util/pageRequestScope'

interface ServerSearchResult {
    embyServer: EmbyServer
    requestStatus: boolean
    success: boolean
    message?: string
    result?: EmbyPageList<SearchItem>
}

const embyServers = ref<EmbyServer[]>([])
const serversLoading = ref(true)
const scrollbarRef = ref<ScrollbarInstance>()
const showBackTop = ref(false)
const searchText = ref('')
const itemTypes = ref<string[]>(['Movie', 'Series'])
const expandedServers = ref<string[]>([])
const submittedSearch = ref<{ text: string, types: string[] }>()
const resultsByServer = ref<Record<string, ServerSearchResult>>({})

const enabledServers = computed(() => embyServers.value.filter(server => server.id && !server.disabled))
const searchResults = computed(() => {
    const selectedTypes = new Set(itemTypes.value)
    return embyServers.value
        .map(server => resultsByServer.value[server.id!])
        .filter((entry): entry is ServerSearchResult => !!entry)
        .map(entry => ({
            ...entry,
            result: entry.result ? {
                ...entry.result,
                Items: entry.result.Items.filter(item => selectedTypes.has(item.Type)),
            } : undefined,
        }))
})
const searchLoading = computed(() => searchResults.value.some(entry => entry.requestStatus))
const completedServers = computed(() => searchResults.value.filter(entry => !entry.requestStatus).length)
const resultCount = computed(() => searchResults.value.reduce((count, entry) => count + (entry.result?.Items.length || 0), 0))

useEmbyServer().listAllEmbyServer().then(list => {
    embyServers.value = list.sort((a, b) => (a.order_by ?? 0) - (b.order_by ?? 0))
}).catch(error => ElMessage.error('获取Emby服务器失败' + error))
    .finally(() => serversLoading.value = false)

function handleScroll({ scrollTop }: { scrollTop: number }) {
    showBackTop.value = scrollTop > 300
}

async function search() {
    if (searchLoading.value || serversLoading.value || !enabledServers.value.length) return
    const text = searchText.value.trim()
    if (!text) return
    if (!itemTypes.value.length) {
        ElMessage.warning('请至少选择一种检索范围')
        return
    }
    submittedSearch.value = { text, types: [...itemTypes.value] }
    resultsByServer.value = {}
    expandedServers.value = enabledServers.value.map(server => server.id!)
    scrollbarRef.value?.setScrollTop(0)
    await Promise.allSettled(enabledServers.value.map(server => singleEmbySearch(server)))
}

async function singleEmbySearch(embyServer: EmbyServer) {
    const query = submittedSearch.value
    const serverId = embyServer.id
    if (!query || !serverId || resultsByServer.value[serverId]?.requestStatus) return
    resultsByServer.value[serverId] = { embyServer, requestStatus: true, success: false }
    try {
        const response = await embyApi.search(serverId, query.text, query.types, 0, 30)
        const result: EmbyPageList<SearchItem> = JSON.parse(response)
        resultsByServer.value[serverId] = { embyServer, requestStatus: false, success: true, result }
        if (!result.Items.length) {
            expandedServers.value = expandedServers.value.filter(id => id !== serverId)
        }
    } catch (error) {
        if (isPageRequestCancelled(error)) {
            resultsByServer.value[serverId].requestStatus = false
            return
        }
        resultsByServer.value[serverId] = {
            embyServer, requestStatus: false, success: false,
            message: error instanceof Error ? error.message : String(error),
        }
    }
}
</script>

<style scoped>
.search-page {
    position: relative;
    height: calc(100vh - 30px);
}

.search-scroll {
    height: 100%;
    padding: 18px 24px 36px;
}

.search-hero {
    margin-bottom: 22px;
    padding: 24px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 14px;
    background: linear-gradient(135deg, rgba(64, 158, 255, 0.12), rgba(29, 29, 29, 0.4) 42%, var(--el-bg-color-overlay, #1d1d1d));
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.16);
}

.search-hero h1 {
    margin: 8px 0 16px;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: clamp(26px, 3vw, 38px);
    line-height: 1.2;
}

.search-description {
    margin: 0 0 16px;
    color: var(--el-text-color-regular, #cfd3dc);
    font-size: 14px;
    line-height: 1.8;
}

.search-meta-row,
.search-type-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 9px;
}

.search-form {
    margin-top: 22px;
}

.search-type-label {
    color: var(--el-text-color-secondary, #909399);
    font-size: 13px;
}

.search-input-row {
    display: flex;
    gap: 10px;
    margin-top: 14px;
}

.search-input-row .el-input {
    min-width: 0;
    flex: 1;
}

.search-input-row .el-button {
    gap: 6px;
}

.search-summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 6px 14px;
    margin-left: auto;
    color: var(--el-text-color-secondary, #909399);
    font-size: 12px;
    line-height: 1.5;
}

.search-summary span {
    white-space: nowrap;
}

.search-section-title {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: 9px;
}

.section-mark {
    flex: 0 0 4px;
    height: 18px;
    border-radius: 3px;
    background: var(--el-color-primary, #409eff);
}

.search-section-title h2 {
    margin: 0;
    overflow-wrap: anywhere;
    color: var(--el-text-color-primary, #dcdfe6);
    font-size: 17px;
    line-height: 1.5;
}

.section-count {
    flex-shrink: 0;
    color: var(--el-text-color-secondary, #909399);
    background: var(--el-fill-color-light, #262727);
    border-color: var(--el-border-color-extra-light, #2b2b2c);
}

.search-server-list {
    border: 0;
}

.search-server-section {
    margin-bottom: 22px;
    padding: 0 22px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 12px;
    background: var(--el-bg-color-overlay, #1d1d1d);
}

.search-server-section :deep(.el-collapse-item__header) {
    height: auto;
    min-height: 62px;
    gap: 14px;
    border-bottom: 0;
    background: transparent;
}

.search-server-section :deep(.el-collapse-item__title) {
    min-width: 0;
    padding: 12px 0;
}

.search-server-section :deep(.el-collapse-item__wrap) {
    border-bottom: 0;
    background: transparent;
}

.search-server-section :deep(.el-collapse-item__content) {
    padding-bottom: 22px;
}

.search-server-status {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 6px;
    margin-left: auto;
    font-size: 12px;
}

.is-searching {
    color: var(--el-color-primary, #409eff);
}

.is-failed {
    color: var(--el-color-warning, #e6a23c);
}

.is-success {
    color: var(--el-color-success, #67c23a);
}

.is-empty {
    color: var(--el-text-color-secondary, #909399);
}

.search-server-arrow {
    margin-left: 6px;
    color: var(--el-text-color-secondary, #909399);
    transform: rotate(-90deg);
    transition: transform 0.2s ease;
}

.search-server-section :deep(.el-collapse-item__header.is-active) .search-server-arrow {
    transform: rotate(0);
}

.search-result-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
}

.search-result-grid :deep(.item-card) {
    box-sizing: border-box;
    max-width: 100%;
    margin: 0;
}

.search-result-skeleton {
    box-sizing: border-box;
    width: 293px;
    max-width: 100%;
    min-height: 142px;
    padding: 18px;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: var(--el-border-radius-base, 4px);
    background: var(--el-bg-color-overlay, #1d1d1d);
}

.search-skeleton-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 25px;
}

.search-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 18px 0;
    text-align: center;
}

.search-error .el-text {
    overflow-wrap: anywhere;
}

.search-back-top {
    position: absolute;
    right: 20px;
    bottom: 20px;
    z-index: 1;
}

@media (max-width: 720px) {
    .search-scroll {
        padding: 12px 12px 24px;
    }

    .search-hero {
        padding: 18px;
    }

    .search-server-section {
        padding: 0 16px;
    }

    .search-result-grid {
        justify-content: center;
    }
}
</style>
