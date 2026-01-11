<template>
  <div>
    <h1>Settings</h1>
    <form class="row" @submit.prevent="scrap">
      <input id="greet-input" v-model="url" placeholder="Enter a url..." />
      <button type="submit">GO</button>
    </form>
    <p>{{ scrapResult }}</p>

    <RouterLink to="/">Go to Home</RouterLink>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const scrapResult = ref('')
const url = ref('')

async function scrap() {
  try {
    // Perhatikan key di sini: "waitConfig" di JS harus match dengan "wait_config" di Rust (snake_case di Rust -> camelCase di JS conversion by Tauri)
    // Tauri secara default mengkonversi snake_case arguments di Rust command menjadi camelCase di JS invocation.
    // Jadi argument `wait_config` di Rust menjadi `waitConfig` di JS.
    scrapResult.value = await invoke('scrap_by_rules')
  } catch (error) {
    console.error(error)
    scrapResult.value = `Error: ${JSON.stringify(error)}`
  }
}
</script>
