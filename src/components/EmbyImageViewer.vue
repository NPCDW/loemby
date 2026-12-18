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

function isEmbyImage(element: EventTarget | null): element is HTMLImageElement {
    if (!(element instanceof HTMLImageElement)) {
        return false
    }
    const source = element.currentSrc || element.src
    if (!source) {
        return false
    }
    try {
        return new URL(source, window.location.href).pathname.includes('/image/emby')
    } catch {
        return false
    }
}

function destroyViewer() {
    imageViewer?.destroy()
    imageViewer = null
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
            },
        })
        imageViewer.show()
    } catch (error) {
        destroyViewer()
        ElMessage.error('打开应用内图片查看器失败：' + error)
    }
}

function openImage(event: MouseEvent) {
    if (event.target instanceof Element && event.target.closest('.viewer-container')) {
        return
    }
    if (!isEmbyImage(event.target)) {
        return
    }

    event.preventDefault()
    showImage(event.target.currentSrc || event.target.src, event.target.alt)
}

interface ImageViewerRequest {
    src: string
    alt?: string
}

function showRequestedImage(request: ImageViewerRequest) {
    showImage(request.src, request.alt)
}

onMounted(() => {
    document.addEventListener('contextmenu', openImage)
    useEventBus().on('view-image', showRequestedImage)
})
onUnmounted(() => {
    document.removeEventListener('contextmenu', openImage)
    useEventBus().remove('view-image', showRequestedImage)
    destroyViewer()
})
</script>

<style scoped>
.viewer-image-source {
    display: none;
}
</style>
