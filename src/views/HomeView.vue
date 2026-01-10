<template>
  <div>
    <h1>Scrap Testing <small>v0.1.0-HOME</small></h1>
    <p>URL to scrap:</p>
    <form class="row" @submit.prevent="scrap">
      <input id="greet-input" v-model="url" placeholder="Enter a url..." />
      <button type="submit">GO</button>
    </form>
    <p>{{ scrapResult }}</p>
    <RouterLink to="/settings">Go to Settings</RouterLink>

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

const scrapResult = ref('')
const url = ref('')
const isLoading = ref(false)

async function scrap() {
  if (!url.value) return

  isLoading.value = true
  scrapResult.value = ''

  try {
    scrapResult.value = await invoke('scrap', { name: url.value })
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
