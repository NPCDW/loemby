<script setup lang="ts">
import StartupErrorPage from './page/StartupError.vue'
import { useRuntimeConfig } from './store/runtimeConfig'

const runtimeConfigStore = useRuntimeConfig()
</script>

<template>
  <StartupErrorPage v-if="runtimeConfigStore.startupError" :error="runtimeConfigStore.startupError" />
  <router-view v-else></router-view>
</template>

<style scoped>
</style>
