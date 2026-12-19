<template>
    <img ref="viewerImage" class="viewer-image-source" alt="" aria-hidden="true" />
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { useEventBus } from '../store/eventBus'
import Viewer from 'viewerjs'
import 'viewerjs/dist/viewer.css'

const viewerImage = ref<HTMLImageElement | null>(null)
let imageViewer: Viewer | null = null

function isViewableImage(element: HTMLImageElement) {
    const sourceAttribute = element.getAttribute('src')
    if (!sourceAttribute || sourceAttribute === 'undefined' || sourceAttribute === 'null') {
        return false
    }
    const source = element.currentSrc || element.src
    if (!source || source.startsWith('data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP')) {
        return false
    }
    try {
        const pathname = new URL(source, window.location.href).pathname
        if (/\/(undefined|null)(?:\/|$)/.test(pathname)) {
            return false
        }
        return pathname.includes('/image/emby')
            || (element.closest('.episode-card') !== null && element.complete && element.naturalWidth > 0)
    } catch {
        return false
    }
}

function destroyViewer() {
    imageViewer?.destroy()
    imageViewer = null
}

async function copyImageUrl(url: string) {
    try {
        try {
            await navigator.clipboard.writeText(url)
        } catch {
            const input = document.createElement('textarea')
            input.value = url
            input.style.position = 'fixed'
            input.style.left = '-9999px'
            input.style.opacity = '0'
            document.body.appendChild(input)
            try {
                input.select()
                if (!document.execCommand('copy')) {
                    throw new Error('Clipboard copy failed')
                }
            } finally {
                input.remove()
            }
        }
        ElMessage.success('图片链接已复制')
    } catch {
        ElMessage.error('复制图片链接失败')
    }
}

function showImage(source: string, alt = '') {
    const sourceImage = viewerImage.value
    if (!sourceImage) {
        return
    }

    try {
        destroyViewer()
        sourceImage.src = source
        sourceImage.alt = alt
        imageViewer = new Viewer(sourceImage, {
            backdrop: 'rgba(0, 0, 0, 0.92)',
            keyboard: true,
            navbar: false,
            title: false,
            toolbar: {
                zoomIn: true,
                zoomOut: true,
                oneToOne: true,
                reset: true,
                rotateLeft: true,
                rotateRight: true,
                copyLink: {
                    show: true,
                    click: () => {
                        void copyImageUrl(sourceImage.currentSrc || sourceImage.src)
                    },
                },
            },
            className: 'emby-image-viewer',
        })
        imageViewer.show()
        const copyButton = document.querySelector('.emby-image-viewer .viewer-copy-link')
        copyButton?.setAttribute('aria-label', '复制图片链接')
        copyButton?.setAttribute('title', '复制图片链接')
    } catch (error) {
        destroyViewer()
        ElMessage.error('打开应用内图片查看器失败：' + error)
    }
}

function getImageTarget(event: MouseEvent): HTMLImageElement | null {
    const imageInEventPath = event.composedPath().find((target): target is HTMLImageElement => target instanceof HTMLImageElement)
    if (imageInEventPath) {
        return imageInEventPath
    }

    if (!(event.target instanceof Element)) {
        return null
    }
    const imageRegion = event.target.closest('.episode-cover, .background-pattern')
    return imageRegion?.querySelector('img') ?? null
}

function openImage(event: MouseEvent) {
    if (event.target instanceof Element && event.target.closest('.viewer-container')) {
        event.preventDefault()
        return
    }

    const image = getImageTarget(event)
    if (!image || !isViewableImage(image)) {
        return
    }

    event.preventDefault()
    const source = image.currentSrc || image.src
    showImage(source, image.alt)
}

interface ImageViewerRequest {
    src: string
    alt?: string
}

function showRequestedImage(request: ImageViewerRequest) {
    showImage(request.src, request.alt)
}

onMounted(() => {
    window.addEventListener('contextmenu', openImage, true)
    useEventBus().on('view-image', showRequestedImage)
})
onUnmounted(() => {
    window.removeEventListener('contextmenu', openImage, true)
    useEventBus().remove('view-image', showRequestedImage)
    destroyViewer()
})
</script>

<style scoped>
.viewer-image-source {
    display: none;
}
</style>

<style>
.emby-image-viewer .viewer-copy-link::before {
    box-sizing: border-box;
    width: 11px;
    height: 13px;
    margin: 5px;
    border: 1.5px solid #fff;
    border-radius: 2px;
    box-shadow: -4px 3px 0 -1px rgba(0, 0, 0, 0.8), -4px 3px 0 0 #fff;
    content: '';
    display: block;
    transform: translate(2px, -1px);
}
</style>
