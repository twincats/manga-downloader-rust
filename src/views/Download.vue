<template>
  <div class="">
    <div class="flex gap-2">
      <n-input
        v-model:value="downloadUrl"
        placeholder="Enter download URL"
        type="text"
      />
      <n-button
        tertiary
        type="primary"
        @click="scrape(downloadUrl, activeSiteRule)"
      >
        Go
      </n-button>
      <n-button
        @click="downloadAllSelected"
        type="primary"
        secondary
        :disabled="checkedRowKeysRef.length === 0"
      >
        <template #icon>
          <n-icon><DownloadIcon /></n-icon>
        </template>
      </n-button>
    </div>
    <div class="bg-dark-400 rounded-md p-2 my-2">
      <div class="text-sm font-medium">Select site rule:</div>
      <div class="bg-dark-500 p-2 rounded-md mt-1 overflow-auto">
        <n-radio-group v-model:value="activeSiteRule" name="radiogroup">
          <n-space>
            <n-radio
              v-for="site in listScrapRules"
              :key="site.site_key"
              :value="site.site_key"
              :label="site.name"
            />
          </n-space>
        </n-radio-group>
      </div>
    </div>
    <div class="bg-dark-400 rounded-md p-2 my-2">
      manga : {{ mangaData?.title }}<br />
    </div>
    <div>
      <n-data-table
        :columns="columns"
        :bordered="false"
        :single-line="false"
        :data="chapter"
        :row-key="rowKey"
        :pagination="{
          pageSize: 5,
        }"
        @update:checked-row-keys="handleCheck"
      />
    </div>
    <!-- modal data -->
    <n-modal v-model:show="modalVisible" :mask-closable="false">
      <n-card
        style="width: 600px"
        title="Download Progress"
        :bordered="false"
        size="huge"
        role="dialog"
        aria-modal="true"
      >
        <template #header-extra>
          <n-button circle tertiary size="tiny" @click="modalVisible = false">
            <template #icon>
              <n-icon><CloseIcon /></n-icon>
            </template>
          </n-button>
        </template>
        <div class="w-full text-center">
          <div class="mb-2" v-if="checkedRowKeysRef.length > 0">
            Manga Chapter
            <n-progress
              type="line"
              :percentage="progress.chapterPercentage"
              indicator-placement="inside"
              processing
              :border-radius="4"
            />
            {{ progress.indexChapter }} / {{ progress.totalChapter }}
          </div>
          <div>
            Chapter Pages
            <n-progress
              type="line"
              status="success"
              :percentage="progress.downloadPercentage"
              indicator-placement="inside"
              processing
              :border-radius="4"
            />
            {{ progress.indexPage }} / {{ progress.totalPages }}
          </div>
        </div>
      </n-card>
    </n-modal>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { SiteUpsert, MangaData, ChapterData } from '../type/scrape'
import type { DataTableColumns, DataTableRowKey } from 'naive-ui'
import { NButton } from 'naive-ui'
import { Download as DownloadIcon, Close as CloseIcon } from '@vicons/ionicons5'
import { getDownloadDir } from '../helper'

const downloadUrl = ref('')
const downloadError = ref('')
const activeSiteRule = ref('')
const message = useMessage()

const listScrapRules = ref<SiteUpsert[]>([])
const scrapError = ref('')
const getListScrapRules = async () => {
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

const getScrapRule = (siteKey: string) => {
  return listScrapRules.value.find(site => site.site_key === siteKey)
}

const chapter = computed(() => {
  return mangaData.value?.chapters || []
})
const mangaData = ref<MangaData | null>(null)
const scrape = async (url: string, site_key: string) => {
  if (!url) {
    scrapError.value = `Error: URL is empty`
    message.error(scrapError.value)
    return
  }
  try {
    const rule = getScrapRule(site_key)
    if (!rule) {
      scrapError.value = `Error: Site rule not found for ${site_key}`
      message.error(scrapError.value)
      return
    }
    const mangaDataResult: string = await invoke('scrap_by_rules', {
      id: url,
      siteRule: JSON.parse(rule.manga_rule_json),
    })
    mangaData.value = JSON.parse(mangaDataResult)
  } catch (error) {
    console.error(error)
    scrapError.value = `Error: ${JSON.stringify(error)}`
  }
}

//isi table
function rowKey(row: ChapterData) {
  return row.chapter_id
}
const checkedRowKeysRef = ref<DataTableRowKey[]>([])
function handleCheck(rowKeys: DataTableRowKey[]) {
  checkedRowKeysRef.value = rowKeys
}
function createColumns({
  downloadChapter,
}: {
  downloadChapter: (rowData: ChapterData) => Promise<void> | void
}): DataTableColumns<ChapterData> {
  return [
    {
      type: 'selection',
    },
    {
      title: 'Chapter ID',
      key: 'chapter_id',
    },
    {
      title: 'Chapter',
      key: 'chapter',
    },
    {
      title: 'Chapter Title',
      key: 'chapter_title',
    },
    {
      title: 'Chapter Volume',
      key: 'chapter_volume',
    },
    {
      title: 'Group Name',
      key: 'group_name',
    },
    {
      title: 'Language',
      key: 'language',
    },
    {
      title: 'Release Time',
      key: 'time',
    },
    {
      title: 'Action',
      key: 'actions',
      render(row) {
        return h(
          NButton,
          {
            size: 'small',
            onClick: () => downloadChapter(row),
            disabled: checkedRowKeysRef.value.length > 0,
          },
          { default: () => 'Download' }
        )
      },
    },
  ]
}

const columns = createColumns({
  async downloadChapter(rowData: ChapterData) {
    console.info(`chapter = ${rowData.chapter}`)
    downloadOneChapter(rowData.chapter_id)
  },
})

const downloadOneChapter = async (id: string) => {
  try {
    const rule = getScrapRule(activeSiteRule.value)

    if (!rule) {
      downloadError.value = `Error: Site rule not found for ${activeSiteRule.value}`
      return
    }
    // display progress dialog
    modalVisible.value = true
    const chapterResult: string = await invoke('scrap_by_rules', {
      id: id,
      siteRule: JSON.parse(rule.chapter_rule_json),
    })
    //   console.log('Chapter result', JSON.parse(chapterResult).pages)
    const row = findChapterByChapterId(id)
    const localPath = await getDownloadDir(
      mangaData.value?.title || '',
      row?.chapter || '000'
    )

    const downloadResult: string = await invoke('download_chapter', {
      localPath: localPath,
      pages: JSON.parse(chapterResult).pages,
    })
    message.success(downloadResult)
  } catch (error) {
    console.error(error)
    downloadError.value = `Error: ${JSON.stringify(error)}`
    message.error(downloadError.value)
    // hide progress dialog
    modalVisible.value = false
  }
}

const downloadAllSelected = async () => {
  if (checkedRowKeysRef.value.length === 0) {
    message.error('Please select at least one chapter')
    return
  }
  const rule = getScrapRule(activeSiteRule.value)
  if (!rule) {
    downloadError.value = `Error: Site rule not found for ${activeSiteRule.value}`
    return
  }
  try {
    // display progress dialog
    modalVisible.value = true
    progress.indexChapter = 0
    progress.totalChapter = checkedRowKeysRef.value.length
    for (const rowKey of checkedRowKeysRef.value) {
      const chapterResult: string = await invoke('scrap_by_rules', {
        id: rowKey.toString(),
        siteRule: JSON.parse(rule.chapter_rule_json),
      })
      // find chapter name by chapter_id
      const row = findChapterByChapterId(rowKey.toString())
      const localPath = await getDownloadDir(
        mangaData.value?.title || '',
        row?.chapter || '000'
      )
      const downloadResult: string = await invoke('download_chapter', {
        localPath: localPath,
        pages: JSON.parse(chapterResult).pages,
      })
      message.success(downloadResult + ` Chapter ${row?.chapter || '000'}`)
      progress.indexChapter++
      progress.chapterPercentage = Math.round(
        (progress.indexChapter / progress.totalChapter) * 100
      )
    }
  } catch (error) {
    console.error(error)
    downloadError.value = `Error: ${JSON.stringify(error)}`
    message.error(downloadError.value)
    // hide progress dialog
    modalVisible.value = false
  }
}

const findChapterByChapterId = (chapterId: string) => {
  return chapter.value.find(chap => chap.chapter_id === chapterId)
}

interface DownloadProgress {
  finished: number
  total: number
}

//download progress
const modalVisible = ref(false)
const progress = reactive({
  downloadPercentage: 0,
  chapterPercentage: 0,
  indexPage: 0,
  totalPages: 0,
  indexChapter: 0,
  totalChapter: 0,
})

/// listen emmit
listen<DownloadProgress>('download_progress', e => {
  console.log(e.payload)
  progress.downloadPercentage = Math.round(
    (e.payload.finished / e.payload.total) * 100
  )
  progress.indexPage = e.payload.finished
  progress.totalPages = e.payload.total
})

onMounted(() => {
  getListScrapRules()
})
</script>
