<template>
    <div class="startup-error-page">
        <div class="startup-error-card">
            <div class="error-header">
                <div class="error-icon-wrap" :class="error.kind">
                    <el-icon :size="28">
                        <WarningFilled v-if="error.kind === 'db_migration'" />
                        <CircleCloseFilled v-else />
                    </el-icon>
                </div>
                <div class="error-title-group">
                    <div class="error-title-row">
                        <h1 class="error-title">{{ error.title }}</h1>
                        <el-tag
                            disable-transitions
                            :type="kindTagType"
                            size="small"
                            effect="plain"
                        >
                            {{ kindLabel }}
                        </el-tag>
                        <el-tag
                            v-if="error.version"
                            disable-transitions
                            type="info"
                            size="small"
                            effect="plain"
                        >
                            v{{ error.version }}
                        </el-tag>
                    </div>
                    <p class="error-message">{{ error.message }}</p>
                </div>
            </div>

            <!-- 数据库迁移失败专属提示：提示用户重新下载应用 -->
            <div v-if="error.kind === 'db_migration'" class="redownload-banner" role="alert">
                <div class="redownload-banner-header">
                    <el-icon :size="18" class="redownload-icon"><Download /></el-icon>
                    <span class="redownload-title">建议重新下载并安装最新版本应用</span>
                </div>
                <div class="redownload-desc">
                    数据库迁移失败通常是由于当前客户端版本低于数据库已升级的结构版本（例如多设备同步了新版数据库），或安装包内置迁移脚本损坏所致。请前往官方发布页面重新下载最新版本的应用程序并覆盖安装。
                </div>
                <div class="redownload-actions">
                    <el-button type="warning" :loading="openingRelease" @click="openReleaseDownload">
                        <el-icon style="margin-right: 6px;"><Download /></el-icon>
                        重新下载应用（GitHub Releases）
                    </el-button>
                </div>
            </div>

            <!-- 配置文件错误参考示例 -->
            <div v-if="error.kind === 'config_format'" class="hint-panel">
                <div class="hint-title">排查建议与默认配置示例（app-config.json）</div>
                <div class="hint-desc">
                    请确认文件为合法的 UTF-8 JSON 格式（注意末尾不能有多余逗号），<code>log_level</code> 支持 <code>trace / debug / info / warn / error / off</code>，<code>database_type</code> 支持 <code>sqlite / postgres</code>。若无法修复，可备份后删除该文件并重启应用以自动恢复默认配置。
                </div>
                <pre class="config-sample">{
    "log_level": "info",
    "database_type": "sqlite",
    "database_url": ""
}</pre>
            </div>

            <!-- 数据库连接失败排查提示 -->
            <div v-if="error.kind === 'db_connect'" class="hint-panel">
                <div class="hint-title">排查建议</div>
                <div v-if="error.db_type === 'postgres'" class="hint-desc">
                    1. 请检查 PostgreSQL 服务是否已正常启动，且当前设备网络能够访问目标主机与端口。<br />
                    2. 请检查配置文件 <code>app-config.json</code> 中的 <code>database_url</code>（用户名、密码、地址端口及数据库名）是否正确。
                </div>
                <div v-else class="hint-desc">
                    1. 请检查本地数据库目录与文件读写权限是否正常，磁盘空间是否充足。<br />
                    2. 请确认数据库文件未被其他进程独占锁定，且文件本身未损坏。
                </div>
            </div>

            <!-- 环境与路径信息 -->
            <div class="meta-section" v-if="error.config_path || error.db_type || error.db_target">
                <div class="meta-row" v-if="error.db_type">
                    <span class="meta-label">数据库类型</span>
                    <span class="meta-value">{{ error.db_type }}</span>
                </div>
                <div class="meta-row" v-if="error.db_target">
                    <span class="meta-label">{{ error.db_type === 'postgres' ? '连接地址' : '数据库路径' }}</span>
                    <span class="meta-value mono">{{ error.db_target }}</span>
                </div>
                <div class="meta-row" v-if="error.config_path">
                    <span class="meta-label">配置文件路径</span>
                    <span class="meta-value mono">{{ error.config_path }}</span>
                </div>
            </div>

            <!-- 具体错误详情 -->
            <div class="detail-section">
                <div class="detail-header">
                    <span class="detail-title">错误异常详情</span>
                    <el-button text type="primary" size="small" @click="copyErrorDetail">
                        <el-icon style="margin-right: 4px;"><CopyDocument /></el-icon>
                        复制异常信息
                    </el-button>
                </div>
                <pre class="detail-box">{{ error.detail }}</pre>
            </div>

            <!-- 底部操作栏 -->
            <div class="action-footer">
                <div class="folder-actions">
                    <el-button plain size="default" @click="openFolder('config')">
                        <el-icon style="margin-right: 6px;"><FolderOpened /></el-icon>
                        打开配置目录
                    </el-button>
                    <el-button
                        v-if="error.db_type === 'sqlite'"
                        plain
                        size="default"
                        @click="openFolder('db')"
                    >
                        <el-icon style="margin-right: 6px;"><FolderOpened /></el-icon>
                        打开数据库目录
                    </el-button>
                    <el-button plain size="default" @click="openFolder('log')">
                        <el-icon style="margin-right: 6px;"><Document /></el-icon>
                        打开日志目录
                    </el-button>
                </div>
                <div class="primary-actions">
                    <el-button
                        type="primary"
                        size="default"
                        :loading="restarting"
                        @click="handleRestart"
                    >
                        <el-icon style="margin-right: 6px;"><RefreshRight /></el-icon>
                        重启应用
                    </el-button>
                </div>
            </div>
        </div>
    </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { ElButton, ElIcon, ElMessage, ElTag } from 'element-plus';
import {
    CircleCloseFilled,
    CopyDocument,
    Document,
    Download,
    FolderOpened,
    RefreshRight,
    WarningFilled,
} from '@element-plus/icons-vue';
import invokeApi, { StartupError } from '../api/invokeApi';
import { useRuntimeConfig } from '../store/runtimeConfig';
import { useGlobalConfig } from '../store/db/globalConfig';
import { useProxyServer } from '../store/db/proxyServer';
import { useNotifyCenter } from '../store/notifyCenter';
import { changePageRequestScope } from '../util/pageRequestScope';
import { useEmbyServer } from '../store/db/embyServer';
import updater_util from '../util/updater_util';

const RELEASE_DOWNLOAD_URL = 'https://github.com/NPCDW/loemby/releases';

const props = defineProps<{
    error: StartupError;
}>();

const runtimeConfigStore = useRuntimeConfig();
const restarting = ref(false);
const openingRelease = ref(false);

const kindLabel = computed(() => {
    switch (props.error.kind) {
        case 'config_format':
            return '配置文件异常';
        case 'db_connect':
            return '数据库连接异常';
        case 'db_migration':
            return '数据库迁移异常';
        default:
            return '启动异常';
    }
});

const kindTagType = computed(() => {
    return props.error.kind === 'db_migration' ? 'warning' : 'danger';
});

async function openFolder(pathType: 'config' | 'db' | 'log') {
    try {
        await invokeApi.open_folder(pathType);
    } catch (err) {
        ElMessage.error(String(err));
    }
}

async function openReleaseDownload() {
    openingRelease.value = true;
    try {
        await invokeApi.open_url(RELEASE_DOWNLOAD_URL);
    } catch (err) {
        ElMessage.error(`打开下载页面失败: ${err}（请手动访问 ${RELEASE_DOWNLOAD_URL}）`);
    } finally {
        openingRelease.value = false;
    }
}

async function handleRestart() {
    if (restarting.value) return;
    restarting.value = true;
    try {
        const nextError = await invokeApi.retry_startup();
        if (!nextError) {
            await runtimeConfigStore.getRuntimeConfig();
            await changePageRequestScope();
            useGlobalConfig().initCache();
            useProxyServer().initCache();
            useNotifyCenter().listen_tauri_notify();
            useEmbyServer().listenEmbyServerChange();
            void updater_util.checkUpdate();
            runtimeConfigStore.startupError = null;
        } else {
            runtimeConfigStore.startupError = nextError;
            ElMessage.error(`${nextError.title}，请检查修复后再试`);
        }
    } catch (err) {
        ElMessage.error(`重启失败: ${err}`);
    } finally {
        restarting.value = false;
    }
}

async function copyErrorDetail() {
    const lines = [
        `[${props.error.title}] (${props.error.kind})`,
        props.error.version ? `版本: v${props.error.version}` : '',
        props.error.db_type ? `数据库类型: ${props.error.db_type}` : '',
        props.error.db_target ? `数据库目标: ${props.error.db_target}` : '',
        props.error.config_path ? `配置文件: ${props.error.config_path}` : '',
        `提示: ${props.error.message}`,
        `详情: ${props.error.detail}`,
    ].filter(Boolean);

    try {
        await navigator.clipboard.writeText(lines.join('\n'));
        ElMessage.success('异常信息已复制到剪贴板');
    } catch (err) {
        ElMessage.error(`复制失败: ${err}`);
    }
}
</script>

<style scoped>
.startup-error-page {
    min-height: 100vh;
    box-sizing: border-box;
    padding: 32px 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    background-color: var(--loemby-surface-color, #1d1d1d);
    color: var(--el-text-color-primary, #e5eaf3);
}

.startup-error-card {
    width: 100%;
    max-width: var(--page-content-max-width);
    box-sizing: border-box;
    background-color: var(--el-bg-color-overlay, #1c1d1f);
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    border-radius: 12px;
    padding: 28px 30px;
    box-shadow: 0 8px 28px rgba(0, 0, 0, 0.28);
    display: flex;
    flex-direction: column;
    gap: 18px;
}

.error-header {
    display: flex;
    align-items: flex-start;
    gap: 16px;
}

.error-icon-wrap {
    width: 52px;
    height: 52px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    background-color: rgba(245, 108, 108, 0.14);
    color: var(--el-color-danger, #f56c6c);
    border: 1px solid rgba(245, 108, 108, 0.3);
}

.error-icon-wrap.db_migration {
    background-color: rgba(230, 162, 60, 0.15);
    color: var(--el-color-warning, #e6a23c);
    border-color: rgba(230, 162, 60, 0.35);
}

.error-title-group {
    flex: 1;
    min-width: 0;
}

.error-title-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
}

.error-title {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
    color: var(--el-text-color-primary, #e5eaf3);
    line-height: 1.35;
}

.error-message {
    margin: 8px 0 0 0;
    font-size: 14px;
    line-height: 1.6;
    color: var(--el-text-color-regular, #cfd3dc);
}

.redownload-banner {
    background-color: rgba(230, 162, 60, 0.1);
    border: 1px solid rgba(230, 162, 60, 0.38);
    border-radius: 10px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
}

.redownload-banner-header {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--el-color-warning, #e6a23c);
}

.redownload-icon {
    flex-shrink: 0;
}

.redownload-title {
    font-size: 15px;
    font-weight: 600;
}

.redownload-desc {
    font-size: 13px;
    line-height: 1.65;
    color: var(--el-text-color-regular, #cfd3dc);
}

.redownload-actions {
    margin-top: 2px;
    display: flex;
    align-items: center;
    gap: 10px;
}

.hint-panel {
    background-color: var(--el-fill-color-light, #262727);
    border: 1px solid var(--el-border-color-extra-light, #2e3034);
    border-radius: 8px;
    padding: 14px 16px;
}

.hint-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--el-text-color-primary, #e5eaf3);
    margin-bottom: 6px;
}

.hint-desc {
    font-size: 13px;
    line-height: 1.65;
    color: var(--el-text-color-secondary, #a3a6ad);
}

.hint-desc code {
    padding: 1px 6px;
    border-radius: 4px;
    background-color: rgba(255, 255, 255, 0.07);
    color: var(--el-text-color-primary, #e5eaf3);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
}

.config-sample {
    margin: 10px 0 0 0;
    padding: 10px 12px;
    border-radius: 6px;
    background-color: var(--loemby-surface-color, #1d1d1d);
    border: 1px solid var(--el-border-color-extra-light, #2b2b2c);
    color: var(--el-text-color-regular, #cfd3dc);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
    line-height: 1.5;
    overflow-x: auto;
}

.meta-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 16px;
    border-radius: 8px;
    background-color: rgba(255, 255, 255, 0.02);
    border: 1px solid var(--el-border-color-extra-light, #282a2e);
}

.meta-row {
    display: flex;
    align-items: baseline;
    gap: 12px;
    font-size: 13px;
    line-height: 1.5;
}

.meta-label {
    width: 96px;
    flex-shrink: 0;
    color: var(--el-text-color-secondary, #909399);
}

.meta-value {
    flex: 1;
    min-width: 0;
    color: var(--el-text-color-primary, #dcdfe6);
    word-break: break-all;
}

.meta-value.mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
}

.detail-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
}

.detail-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
}

.detail-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--el-text-color-secondary, #909399);
}

.detail-box {
    margin: 0;
    max-height: 160px;
    overflow: auto;
    padding: 12px 14px;
    border-radius: 8px;
    background-color: #161718;
    border: 1px solid var(--el-border-color-lighter, #2e3034);
    color: #f89898;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
    word-break: break-word;
}

.action-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--el-border-color-extra-light, #282a2e);
}

.folder-actions,
.primary-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
}
</style>
