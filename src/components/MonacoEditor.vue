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
