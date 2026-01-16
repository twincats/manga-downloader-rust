<template>
  <div>
    <div class="w-8/12 mx-auto">
      <div style="text-align: center; font-size: 1.2rem">Settings</div>
      <div class="flex gap-2">
        <n-input-group>
          <n-input v-model:value="url" />
          <n-button tertiary type="primary" @click="scrap"> GO </n-button>
        </n-input-group>
        <n-button tertiary type="primary" @click="download">
          Download
        </n-button>
        <n-button type="primary" @click="saveScrapRules"> Save Rules </n-button>
        <n-button type="primary" @click="getListScrapRules">
          Load Rules
        </n-button>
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
      {{ scrapError }} {{ downloadError }} {{ listScrapRules }}
    </div>
    <div class="grid grid-cols-10 mt-2">
      <div class="col-span-9 grid grid-cols-6 gap-2">
        <n-input
          v-model:value="site_upsert.site_key"
          type="text"
          placeholder="site_key"
        />
        <n-input
          v-model:value="site_upsert.name"
          type="text"
          placeholder="name"
        />
        <n-input
          v-model:value="site_upsert.domains"
          type="text"
          placeholder="domains"
        />
        <div class="col-span-3 gap-2 grid grid-cols-4 items-center">
          <n-switch v-model:value="site_upsert.enabled">
            <template #checked> enabled </template>
            <template #unchecked> disabled </template>
          </n-switch>
          <n-checkbox :checked="site_upsert_control.manga_rule_json">
            manga_rule
          </n-checkbox>
          <n-checkbox :checked="site_upsert_control.chapter_rule_json">
            chapter_rule
          </n-checkbox>
          <n-switch
            v-model:value="site_upsert_control.editor_chapter_rule_json"
          >
            <template #checked> chapter_rule </template>
            <template #unchecked> manga_rule </template>
          </n-switch>
        </div>
      </div>
      <div class="flex justify-end gap-2">
        <n-button tertiary type="primary" @click="clickStoreMangaJson">
          <n-icon>
            <Reader />
          </n-icon>
        </n-button>
        <n-button secondary type="primary" @click="clickStoreChapterJson">
          <n-icon>
            <ReaderOutline />
          </n-icon>
        </n-button>
      </div>
    </div>
    <div style="margin-top: 20px"></div>
    <n-split
      direction="horizontal"
      style="height: calc(100vh - 350px); margin-top: 20px"
      :max="0.75"
      :min="0.5"
    >
      <template #1>
        <div :style="{ height: '100%' }">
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
      </template>
      <template #2>
        <div :style="{ height: '100%' }">
          <MonacoEditor
            v-model="scrapResult"
            language="json"
            theme="vs-dark"
            :formatOnLoad="true"
            :readOnly="true"
          />
        </div>
      </template>
    </n-split>
    <!-- <div style="display: flex; gap: 20px; margin-top: 20px">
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
    </div> -->
  </div>
</template>

<script setup lang="ts">
import { ref, reactive } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import MonacoEditor from '../components/MonacoEditor.vue'
import SiteRuleSchema from '../assets/SiteRuleSchema.json'

import { Reader, ReaderOutline } from '@vicons/ionicons5'

interface SiteUpsert {
  site_key: string
  name: string
  domains: string // simpan JSON string: '["domain1.com","m.domain1.com"]'
  manga_rule_json: string // JSON string untuk rule manga
  chapter_rule_json: string // JSON string untuk rule chapter
  enabled: boolean
}

const scrapResult = ref('')
const scrapError = ref('')
const url = ref('')
const code = ref(``)

const site_upsert = reactive<SiteUpsert>({
  site_key: '',
  name: '',
  domains: '',
  manga_rule_json: '',
  chapter_rule_json: '',
  enabled: true,
})

const site_upsert_control = reactive({
  manga_rule_json: false,
  chapter_rule_json: false,
  editor_chapter_rule_json: false,
})

const clickStoreMangaJson = () => {
  try {
    const obj = JSON.parse(code.value)
    site_upsert.manga_rule_json = JSON.stringify(obj)
  } catch {
    site_upsert.manga_rule_json = code.value
  }
  site_upsert_control.manga_rule_json = true
}

const clickStoreChapterJson = () => {
  try {
    const obj = JSON.parse(code.value)
    site_upsert.chapter_rule_json = JSON.stringify(obj)
  } catch {
    site_upsert.chapter_rule_json = code.value
  }
  site_upsert_control.chapter_rule_json = true
}

watchDebounced(
  code,
  newCode => {
    if (newCode) {
      try {
        const c = JSON.parse(newCode)
        if (c.domains && !site_upsert.domains) {
          site_upsert.domains = JSON.stringify(c.domains)
        }
        if (c.site && !site_upsert.name) {
          site_upsert.name = c.site
          site_upsert.site_key = c.site.replace(/\s+/g, '').toLowerCase()
        }
      } catch (e) {}
    }
  },
  { debounce: 300, maxWait: 500 }
)

// perpindahan code ke chapter_rule_json jika editor_chapter_rule_json true
watch(
  () => site_upsert_control.editor_chapter_rule_json,
  chapter_rule => {
    if (chapter_rule) {
      if (code.value) {
        site_upsert_control.manga_rule_json = true
        try {
          const obj = JSON.parse(code.value)
          site_upsert.manga_rule_json = JSON.stringify(obj)
        } catch {
          site_upsert.manga_rule_json = code.value
        }
      }
      if (site_upsert.chapter_rule_json) {
        try {
          const obj = JSON.parse(site_upsert.chapter_rule_json)
          code.value = JSON.stringify(obj, null, 2)
        } catch {
          code.value = site_upsert.chapter_rule_json
        }
      } else {
        code.value = ''
      }
    } else {
      if (code.value) {
        site_upsert_control.chapter_rule_json = true
        try {
          const obj = JSON.parse(code.value)
          site_upsert.chapter_rule_json = JSON.stringify(obj)
        } catch {
          site_upsert.chapter_rule_json = code.value
        }
      }
      if (site_upsert.manga_rule_json) {
        try {
          const obj = JSON.parse(site_upsert.manga_rule_json)
          code.value = JSON.stringify(obj, null, 2)
        } catch {
          code.value = site_upsert.manga_rule_json
        }
      } else {
        code.value = ''
      }
    }
  }
)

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

async function saveScrapRules() {
  try {
    await invoke('rpc', { action: 'site.upsert', payload: site_upsert })
    console.log('Scrap rules saved', site_upsert)
  } catch (error) {
    console.error(error)
    scrapError.value = `Error: ${JSON.stringify(error)}`
  }
}

const listScrapRules = ref<SiteUpsert[]>([])
async function getListScrapRules() {
  try {
    const list = (await invoke('rpc', {
      action: 'site.list',
      payload: {},
    })) as SiteUpsert[]
    console.log('Scrap rules list', list)
    listScrapRules.value = list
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
