<template>
  <div>
    <div style="width: 50%; margin: 0 auto">
      <div style="text-align: center; font-size: 1.2rem">Settings</div>
      <div style="display: flex; gap: 10px">
        <n-input-group>
          <n-input v-model:value="url" />
          <n-button type="primary" @click="scrap"> GO </n-button>
        </n-input-group>
        <n-button type="info" @click="download"> Download </n-button>
      </div>
    </div>

    <div
      style="
        background-color: #222;
        padding: 10px;
        margin-top: 20px;
        height: 50px;
        overflow: auto;
      "
    >
      {{ scrapError }} {{ downloadError }}
    </div>
    <div style="display: flex; gap: 20px; margin-top: 20px">
      <div style="height: 360px; flex: 1; min-width: 0">
        <MonacoEditor
          v-model="code"
          language="json"
          theme="vs-dark"
          modelUri="inmemory://model/scraper-rule.json"
          jsonSchemaUri="inmemory://schema/scraper-rule.schema.json"
          :jsonSchema="SiteRuleSchema"
          :formatOnLoad="true"
        />
      </div>
      <div style="height: 360px; flex: 1; min-width: 0">
        <MonacoEditor
          v-model="scrapResult"
          language="json"
          theme="vs-dark"
          :formatOnLoad="true"
          :readOnly="true"
        />
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import MonacoEditor from '../components/MonacoEditor.vue'
import SiteRuleSchema from '../assets/SiteRuleSchema.json'

const scrapResult = ref('')
const scrapError = ref('')
const url = ref('')
const code = ref(`{
    "site": "Website Name",
    "domains": ["domain.com"],
    "strategy": "static",
    "entry": {"url": "http://example.com"},
    "extract": [{
        "name": "title",
        "type": "css",
        "selector": "#title"
    }]
}`)

async function scrap() {
  try {
    // Perhatikan key di sini: "waitConfig" di JS harus match dengan "wait_config" di Rust (snake_case di Rust -> camelCase di JS conversion by Tauri)
    // Tauri secara default mengkonversi snake_case arguments di Rust command menjadi camelCase di JS invocation.
    // Jadi argument `wait_config` di Rust menjadi `waitConfig` di JS.
    scrapResult.value = await invoke('scrap_by_rules', {
      id: url.value,
      siteRule: JSON.parse(code.value),
    })
  } catch (error) {
    console.error(error)
    scrapError.value = `Error: ${JSON.stringify(error)}`
  }
}

const downloadError = ref('')
async function download() {
  if (!scrapResult.value) {
    downloadError.value = 'Please scrap first'
    return
  }
  try {
    await invoke('download_chapter', {
      localPath: `D:/Tutorial/chapter`,
      pages: JSON.parse(scrapResult.value).pages,
    })
  } catch (error) {
    console.error(error)
    downloadError.value = `Error: ${JSON.stringify(error)}`
  }
}
</script>
