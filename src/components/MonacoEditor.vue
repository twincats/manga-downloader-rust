<template>
  <div ref="editorContainer" :style="containerStyle"></div>
</template>

<script setup lang="ts">
import * as monaco from 'monaco-editor'
import 'monaco-editor/esm/vs/language/json/monaco.contribution'
import EditorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker'
import JsonWorker from 'monaco-editor/esm/vs/language/json/json.worker?worker'
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue'

type JsonSchema = Record<string, unknown>

interface Props {
  modelValue: string
  language?: string
  theme?: 'vs-dark' | 'vs-light'
  textAlign?: 'left' | 'center' | 'right'
  modelUri?: string
  jsonValidate?: boolean
  jsonSchema?: JsonSchema
  jsonSchemaUri?: string
  jsonSchemaFileMatch?: string[]
  formatOnLoad?: boolean
  readOnly?: boolean
}
const props = withDefaults(defineProps<Props>(), {
  language: 'javascript',
  theme: 'vs-dark',
  textAlign: 'left',
  jsonValidate: false,
  formatOnLoad: false,
  readOnly: false,
})

const emit = defineEmits(['update:modelValue', 'change'])

const containerStyle = computed(() => {
  return {
    width: '100%',
    height: '100%',
    '--monaco-text-align': props.textAlign,
  } as unknown as Record<string, string>
})

const editorContainer = ref<HTMLDivElement | null>(null)
let editor: monaco.editor.IStandaloneCodeEditor | null = null
let model: monaco.editor.ITextModel | null = null
let modelUri: string | null = null
let modelChangeDisposable: monaco.IDisposable | null = null

function createDefaultModelUri(language: string) {
  const id =
    globalThis.crypto?.randomUUID?.() ??
    `${Date.now()}-${Math.random().toString(16).slice(2)}`
  const ext = language === 'json' ? 'json' : 'txt'
  return `inmemory://model/${id}.${ext}`
}

function tryFormatJson(value: string) {
  try {
    return JSON.stringify(JSON.parse(value), null, 2)
  } catch {
    return value
  }
}

function applyJsonSchemaOptions() {
  if (!model || model.getLanguageId() !== 'json') return
  if (!props.jsonValidate && !props.jsonSchema) return
  const jsonDefaults = (monaco.languages as any).json?.jsonDefaults
  if (!jsonDefaults) return

  if (!props.jsonSchema) {
    jsonDefaults.setDiagnosticsOptions({
      validate: Boolean(props.jsonValidate),
    })
    return
  }

  const schemaUri = props.jsonSchemaUri ?? 'inmemory://schema/schema.json'
  const fileMatch = props.jsonSchemaFileMatch ?? (modelUri ? [modelUri] : [])

  jsonDefaults.setDiagnosticsOptions({
    validate: true,
    enableSchemaRequest: false,
    schemas: [
      {
        uri: schemaUri,
        fileMatch,
        schema: props.jsonSchema,
      },
    ],
  })
}

function registerJsonSnippets() {
  const globalAny = globalThis as any
  if (globalAny.__scrapingRuleSnippetsRegistered) return

  monaco.languages.registerCompletionItemProvider('json', {
    provideCompletionItems(model, position) {
      const word = model.getWordUntilPosition(position)
      const range = new monaco.Range(
        position.lineNumber,
        word.startColumn,
        position.lineNumber,
        word.endColumn
      )
      const suggestions: monaco.languages.CompletionItem[] = [
        {
          label: 'scraping-rule-template',
          kind: monaco.languages.CompletionItemKind.Snippet,
          insertText: `{
  "site": "\${1:My Manga Site}",
  "domains": ["\${2:example.com}"],
  "strategy": "\${3:static}",
  "wait_config": {
    "container_selectors": [],
    "content_selectors": [],
    "min_text_length": 0,
    "require_image_loaded": false,
    "timeout_ms": 15000,
    "poll_ms": 500
  },
  "entry": {
    "url": "\${4:https://example.com/manga/123}",
    "method": "GET",
    "headers": {}
  },
  "extract": [
    {
      "name": "title",
      "type": "css",
      "selector": "h1",
      "trim": true
    },
    {
      "name": "pages",
      "type": "css",
      "selector": ".page img",
      "attr": ["src"],
      "multiple": true
    }
  ]
}`,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          range,
        },
        {
          label: 'scraping-rule-static',
          kind: monaco.languages.CompletionItemKind.Snippet,
          insertText: `{
  "site": "\${1:Asmotoon}",
  "domains": ["\${2:asmotoon.com}"],
  "strategy": "static",
  "entry": {
    "url": "\${3:https://asmotoon.com/chapter/6478dd70f1a-6478e2d062d/}"
  },
  "extract": [
    {
      "name": "title",
      "type": "css",
      "selector": "\${4:h1}",
      "trim": true
    },
     {
        "name": "chapters",
        "multiple": true,
        "type": "css",
        "selector": "\${5:#chapters a}",
        "children": [
            {
                "name": "url",
                "type": "css",
                "attr": ["href"],
                "regex": "/chapter/([^/]+)"
            },
            {
                "name": "chapter",
                "type": "css",
                "selector": ".text-sm.truncate",
                "trim": true
            },
            {
                "name": "time",
                "type": "css",
                "selector": ".text-xs.text-white\\/50",
                "trim": true
            }
        ]
    }
  ]
}`,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          range,
        },
        {
          label: 'scraping-rule-browser',
          kind: monaco.languages.CompletionItemKind.Snippet,
          insertText: `{
  "site": "\${1:Westmanga}",
  "domains": ["\${2:westmanga.me}"],
  "strategy": "browser",
  "entry": {
    "url": "\${3:https://westmanga.me/comic/{id}}"
  },
  "wait_config": {
    "content_selectors": [
      "div.grid > div[data-slot='card']"
    ]
  },
  "extract": [
    {
      "name": "title",
      "type": "css",
      "selector": "\${4:div[data-slot='card-title']}"
    },
    {
      "name": "chapters",
      "type": "css",
      "selector": "\${5:div.grid > div[data-slot='card']}",
      "multiple": true,
      "children": [
        {
          "name": "chapter",
          "type": "css",
          "selector": "\${5:a > p:first-child}"
        },
        {
          "name": "time",
          "type": "css",
          "selector": "\${6:a > p:last-child}"
        }
      ]
    }
  ]
}`,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          range,
        },
        {
          label: 'scraping-rule-api',
          kind: monaco.languages.CompletionItemKind.Snippet,
          insertText: `{
  "site": "\${1:Mangadex}",
  "domains": [\${2:"api.mangadex.org","mangadex.org"}],
  "strategy": "api",
  "api": {
    "steps": [
      {
        "id": "\${3:step1}",
        "request": {"url": "\${4:http://api.mangadex.org/manga/{id}}"}
      }
    ]
  },
  "extract": [
    {
      "name": "title",
      "type": "json",
      "from": "\${3:step1}",
      "path": "\$5{$.data.attributes.title['ja-ro']}"
    }
  ]
}`,
          insertTextRules:
            monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
          range,
        },
      ]
      return { suggestions }
    },
  })
  globalAny.__scrapingRuleSnippetsRegistered = true
}

function ensureMonacoWorkers() {
  const globalAny = globalThis as any
  if (globalAny.MonacoEnvironment?.getWorker) return

  globalAny.MonacoEnvironment = {
    getWorker(_moduleId: unknown, label: string) {
      if (label === 'json') return new JsonWorker()
      return new EditorWorker()
    },
  }
}

onMounted(() => {
  ensureMonacoWorkers()
  const language = props.language ?? 'javascript'
  modelUri = props.modelUri ?? createDefaultModelUri(language)

  let initialValue = props.modelValue
  if (language === 'json' && props.formatOnLoad) {
    initialValue = tryFormatJson(initialValue)
  }

  model = monaco.editor.createModel(
    initialValue,
    language,
    monaco.Uri.parse(modelUri)
  )

  editor = monaco.editor.create(editorContainer.value!, {
    model,
    theme: props.theme,
    automaticLayout: true,
    minimap: { enabled: false },
    readOnly: props.readOnly,
  })

  applyJsonSchemaOptions()

  if (language === 'json') {
    registerJsonSnippets()
  }

  modelChangeDisposable = editor.onDidChangeModelContent(() => {
    const value = editor!.getValue()
    emit('update:modelValue', value)
    emit('change', value)
  })

  if (initialValue !== props.modelValue) {
    emit('update:modelValue', initialValue)
  }
})

watch(
  () => props.modelValue,
  newVal => {
    if (editor && model && newVal !== model.getValue()) {
      let nextValue = newVal
      if (props.language === 'json' && props.formatOnLoad) {
        nextValue = tryFormatJson(newVal)
      }
      model.setValue(nextValue)
    }
  }
)

watch(
  () => props.theme,
  newTheme => {
    monaco.editor.setTheme(newTheme)
  }
)

watch(
  () => props.language,
  newLanguage => {
    if (!model || !newLanguage) return
    monaco.editor.setModelLanguage(model, newLanguage)
    applyJsonSchemaOptions()
  }
)

watch(
  () => props.readOnly,
  newReadOnly => {
    editor?.updateOptions({ readOnly: newReadOnly })
  }
)

watch(
  () => [
    props.jsonValidate,
    props.jsonSchema,
    props.jsonSchemaUri,
    props.jsonSchemaFileMatch,
  ],
  () => applyJsonSchemaOptions(),
  { deep: true }
)

onBeforeUnmount(() => {
  modelChangeDisposable?.dispose()
  editor?.dispose()
  model?.dispose()
})
</script>

<style>
.monaco-editor,
.monaco-editor .view-lines,
.monaco-editor .margin {
  text-align: var(--monaco-text-align, left);
}
</style>
