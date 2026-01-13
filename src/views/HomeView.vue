<template>
  <div>
    <div style="width: 50%; margin: 0 auto">
      <h1>Scrap Testing <small>v0.1.0-HOME</small></h1>
      <p>URL to scrap: {{ url }}</p>
      <n-input-group>
        <n-input v-model:value="url" />
        <n-button type="primary" @click="scrap"> GO </n-button>
      </n-input-group>
    </div>
    <pre>
      {{ scrapResult }}
    </pre>

    <!-- Loading Overlay -->
    <div v-if="isLoading" class="overlay">
      <div class="loading-content">
        <div class="spinner"></div>
        <p>Loading...</p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

// Definisi interface yang match dengan struct Rust WaitConfig
interface WaitConfig {
  container_selectors?: string[]
  content_selectors?: string[]
  min_text_length?: number
  require_image_loaded?: boolean
  timeout_ms?: number
  poll_ms?: number
  skip_waits?: boolean
  skip_render_stable?: boolean
  skip_navigation_wait?: boolean
  navigation_timeout_ms?: number
}

const scrapResult = ref('')
const url = ref('')
const isLoading = ref(false)

async function scrap() {
  if (!url.value) return

  isLoading.value = true
  scrapResult.value = ''

  try {
    // Type-safe configuration
    const config: WaitConfig = {
      skip_waits: false,
    }

    // Perhatikan key di sini: "waitConfig" di JS harus match dengan "wait_config" di Rust (snake_case di Rust -> camelCase di JS conversion by Tauri)
    // Tauri secara default mengkonversi snake_case arguments di Rust command menjadi camelCase di JS invocation.
    // Jadi argument `wait_config` di Rust menjadi `waitConfig` di JS.
    scrapResult.value = await invoke('scrap', {
      name: url.value,
      waitConfig: config,
    })
  } catch (error) {
    console.error(error)
    scrapResult.value = `Error: ${JSON.stringify(error)}`
  } finally {
    isLoading.value = false
  }
}
</script>

<style scoped>
.overlay {
  position: fixed;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  background-color: rgba(0, 0, 0, 0.7);
  display: flex;
  justify-content: center;
  align-items: center;
  z-index: 9999;
}

.loading-content {
  text-align: center;
  color: white;
}

.spinner {
  border: 4px solid rgba(255, 255, 255, 0.3);
  border-radius: 50%;
  border-top: 4px solid #ffffff;
  width: 40px;
  height: 40px;
  animation: spin 1s linear infinite;
  margin: 0 auto 10px;
}

@keyframes spin {
  0% {
    transform: rotate(0deg);
  }
  100% {
    transform: rotate(360deg);
  }
}
</style>
