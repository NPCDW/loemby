import type { MediaServerType } from '../store/db/embyServer'

export type EmbyProtocol = 'http' | 'https'

export interface EmbyAddress {
    protocol: EmbyProtocol
    hostname: string
    port: string
    // 空路径沿用服务器类型的默认值，已填写的路径（包括 /）不随类型变化。
    path: string
}

export const DEFAULT_EMBY_PATH = '/emby'

export function defaultEmbyPath(serverType: MediaServerType): string {
    return serverType === 'Jellyfin' ? '/' : DEFAULT_EMBY_PATH
}

export function newEmbyAddress(): EmbyAddress {
    return {protocol: 'http', hostname: '', port: '', path: ''}
}

export function parseEmbyAddress(value: string, defaultProtocol: EmbyProtocol = 'http', defaultPath = '/'): EmbyAddress | undefined {
    const match = value.trim().match(/^(?:(https?):\/\/)?([^/?#\s\\]+)(\/[^?#\\]*)?(?:[?#].*)?$/i)
    if (!match) return

    const [, scheme, authority, path] = match
    if (authority.includes('@') || authority.endsWith(':')) return

    const protocol = (scheme?.toLowerCase() ?? defaultProtocol) as EmbyProtocol
    try {
        const url = new URL(`${protocol}://${authority}${path ?? '/'}`)
        return {
            protocol,
            hostname: url.hostname,
            // URL.port omits explicit default ports, such as :443 for HTTPS.
            port: authority.match(/:(\d+)$/)?.[1] ?? '',
            path: path === undefined ? defaultPath : url.pathname
        }
    } catch {
        return
    }
}

export function parsePastedEmbyAddress(value: string, protocol: EmbyProtocol): EmbyAddress | undefined {
    return parseEmbyAddress(value, protocol, '')
}

export function formatEmbyAddress(address: EmbyAddress, serverType: MediaServerType = 'Emby', savedBaseUrl?: string): string | undefined {
    // 编辑其他字段时，保留原始基址拼写（例如没有末尾 / 的根地址）。
    const saved = savedBaseUrl ? parseEmbyAddress(savedBaseUrl) : undefined
    if (saved && saved.protocol === address.protocol && saved.hostname === address.hostname && saved.port === address.port && saved.path === address.path) {
        return savedBaseUrl
    }

    const hostname = address.hostname.trim()
    const port = address.port.trim()
    const path = address.path.trim() || defaultEmbyPath(serverType)
    if (!/^(?:\[[^\]]+\]|[^:/\s?#@\\]+)$/.test(hostname) || /[?#\\]/.test(path)) return
    if (port && (!/^\d+$/.test(port) || Number(port) < 1 || Number(port) > 65535)) return

    const authority = `${hostname}${port ? ':' + port : ''}`
    const parsed = parseEmbyAddress(`${address.protocol}://${authority}${path.startsWith('/') ? path : '/' + path}`)
    if (!parsed) return
    return `${parsed.protocol}://${parsed.hostname}${port ? ':' + port : ''}${parsed.path}`
}
