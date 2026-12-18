<script setup lang="ts">
import EmbyImageViewer from './components/EmbyImageViewer.vue'
import StartupErrorPage from './page/StartupError.vue'
import { useRuntimeConfig } from './store/runtimeConfig'

const runtimeConfigStore = useRuntimeConfig()
</script>

<template>
  <StartupErrorPage v-if="runtimeConfigStore.startupError" :error="runtimeConfigStore.startupError" />
  <router-view v-else></router-view>
  <EmbyImageViewer v-if="!runtimeConfigStore.startupError" />
</template>

<style scoped>
</style>
