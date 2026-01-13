<template>
  <div>
    <div>
      Settings
      <form class="row" @submit.prevent="scrap">
        <input id="greet-input" v-model="url" placeholder="Enter a url..." />
        <button type="submit">GO</button>
      </form>
    </div>

    <RouterLink to="/">Go to Home</RouterLink>
    <div
      style="
        background-color: #222;
        padding: 10px;
        margin-top: 20px;
        height: 50px;
        overflow: auto;
      "
    >
      {{ scrapResult }}
    </div>
    <div style="height: 360px; margin-top: 20px">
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
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import MonacoEditor from '../components/MonacoEditor.vue'
import SiteRuleSchema from '../assets/SiteRuleSchema.json'

const scrapResult = ref('')
const url = ref('')
const code = ref(`{
    "site": "Website Name",
    "domains": ["domain.com"],
    "strategy": "static",
    "entry": {"url": "http://example.com"},
    "extract": [{
        "name": "title",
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
    scrapResult.value = `Error: ${JSON.stringify(error)}`
  }
}
</script>
