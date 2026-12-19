import { invokePageRequest } from '../util/pageRequestScope';

function invokeAppPageRequest(command: string, body: Record<string, unknown>): Promise<string> {
    return invokePageRequest(command, body);
}

/**
 * 校验代理服务器
 */
async function getProxyLocation(proxy_id: string): Promise<string> {
    return invokeAppPageRequest('app_http_get_proxy_location', {
        proxy_id
    });
}

/**
 * 校验反代服务器
 */
async function getReverseProxyLocation(reverse_proxy_id: string): Promise<string> {
    return invokeAppPageRequest('app_http_get_reverse_proxy_location', {
        reverse_proxy_id
    });
}

/**
 * 获取emby图标库
 */
async function getEmbyIconLibrary(url: string): Promise<string> {
    return invokeAppPageRequest('app_http_get_emby_icon_library', {
        url
    });
}

export default {
    getProxyLocation, getReverseProxyLocation, getEmbyIconLibrary
}
