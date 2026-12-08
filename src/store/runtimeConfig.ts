import { defineStore } from 'pinia';
import { ref } from 'vue';
import invokeApi, { StartupError } from "../api/invokeApi.ts";

export const useRuntimeConfig = defineStore('runtimeConfig', () => {
    const runtimeConfig = ref<RuntimeConfig>()
    const startupError = ref<StartupError | null>(null)

    async function checkStartupError(): Promise<StartupError | null> {
        try {
            startupError.value = await invokeApi.get_startup_error();
        } catch (err) {
            startupError.value = {
                kind: 'config_format',
                version: import.meta.env.VITE_APP_VERSION || '',
                title: '应用初始化状态获取失败',
                message: '无法从后端获取应用启动状态，请尝试重启应用或查看运行日志。',
                detail: String(err),
            };
        }
        return startupError.value;
    }

    async function getRuntimeConfig() {
        runtimeConfig.value = await invokeApi.get_runtime_config();
    }

    function setFallbackStartupError(err: unknown) {
        startupError.value = {
            kind: 'db_connect',
            version: import.meta.env.VITE_APP_VERSION || '',
            title: '运行时配置加载失败',
            message: '应用运行时环境尚未就绪，请检查配置文件与数据库状态后重启应用。',
            detail: String(err),
        };
    }

    return { getRuntimeConfig, runtimeConfig, startupError, checkStartupError, setFallbackStartupError }
})

export interface RuntimeConfig {
    version: string,
    app_config: {
        log_level: string,
        database_type: string,
        database_url: string,
    },
    axum_port: number,
}