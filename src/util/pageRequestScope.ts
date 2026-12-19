import { invoke } from '@tauri-apps/api/core';
import { ref } from 'vue';
import { generateGuid } from './uuid_util';

const currentScopeId = ref<string>();
let activeScopeId: string | undefined;
let activeRouteKey: string | undefined;
let activeRouteIsCached = false;
let scopeTransition = Promise.resolve();
const pageRequestRetries = new Map<string, Set<(scopeId: string) => void>>();

export function getPageRequestScopeId(): string | undefined {
    return currentScopeId.value;
}

export function isPageRequestCancelled(error: unknown): boolean {
    const message = error instanceof Error ? error.message : String(error);
    return message.includes('page request canceled') || message.includes('page request scope has ended');
}

export function changePageRequestScope(routeKey?: string, routeIsCached?: boolean): Promise<void> {
    const transition = scopeTransition.then(() => installNextPageRequestScope(routeKey, routeIsCached));
    scopeTransition = transition.catch(() => undefined);
    return transition;
}

export function invokePageRequest<T>(
    command: string,
    body: Record<string, unknown>,
    retryWhenCachedPageReturns = true,
): Promise<T> {
    const requestScopeId = activeScopeId;
    const requestRouteKey = activeRouteKey;
    const canRetry = retryWhenCachedPageReturns && activeRouteIsCached && requestRouteKey !== undefined;
    const invokeRequest = (scopeId?: string) => invoke<T>(command, { body, requestScope: scopeId ?? null });

    return invokeRequest(requestScopeId).catch(error => {
        if (!isPageRequestCancelled(error) || !canRetry) {
            throw error;
        }
        return retryAfterPageActivation(requestRouteKey, invokeRequest, requestScopeId);
    });
}

function retryAfterPageActivation<T>(
    routeKey: string,
    invokeRequest: (scopeId?: string) => Promise<T>,
    cancelledScopeId?: string,
): Promise<T> {
    return new Promise<T>((resolve, reject) => {
        const retry = (scopeId: string) => {
            void invokeRequest(scopeId).then(resolve).catch(error => {
                if (!isPageRequestCancelled(error)) {
                    reject(error);
                    return;
                }

                const currentScopeId = activeScopeId;
                if (activeRouteKey === routeKey && currentScopeId && currentScopeId !== scopeId) {
                    retry(currentScopeId);
                    return;
                }
                queuePageRequestRetry(routeKey, retry);
            });
        };

        const currentScopeId = activeScopeId;
        if (activeRouteKey === routeKey && currentScopeId && currentScopeId !== cancelledScopeId) {
            retry(currentScopeId);
        } else {
            queuePageRequestRetry(routeKey, retry);
        }
    });
}

function queuePageRequestRetry(routeKey: string, retry: (scopeId: string) => void) {
    let retries = pageRequestRetries.get(routeKey);
    if (!retries) {
        retries = new Set();
        pageRequestRetries.set(routeKey, retries);
    }
    retries.add(retry);
}

function retryRequestsForActivePage(routeKey: string, scopeId: string) {
    const retries = pageRequestRetries.get(routeKey);
    if (!retries) {
        return;
    }
    pageRequestRetries.delete(routeKey);
    retries.forEach(retry => retry(scopeId));
}

async function installNextPageRequestScope(nextRouteKey?: string, nextRouteIsCached?: boolean): Promise<void> {
    const previousScopeId = activeScopeId;
    const nextActiveRouteKey = nextRouteKey ?? activeRouteKey;
    const nextActiveRouteIsCached = nextRouteIsCached ?? activeRouteIsCached;
    const scopeId = generateGuid();
    let scopeStarted = false;
    try {
        await invoke('begin_page_request_scope', { scopeId });
        scopeStarted = true;
    } catch {
        // Startup-error pages can run before the backend request registry exists.
    }

    if (previousScopeId) {
        await invoke('cancel_page_request_scope', { scopeId: previousScopeId }).catch(() => undefined);
    }

    activeScopeId = scopeStarted ? scopeId : undefined;
    activeRouteKey = nextActiveRouteKey;
    activeRouteIsCached = nextActiveRouteIsCached;
    currentScopeId.value = activeScopeId;
    if (activeScopeId && activeRouteKey) {
        retryRequestsForActivePage(activeRouteKey, activeScopeId);
    }
}
