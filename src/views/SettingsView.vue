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
        :jsonSchema="jsonSchemaObj"
        :formatOnLoad="true"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import MonacoEditor from '../components/MonacoEditor.vue'

const scrapResult = ref('')
const url = ref('')
const code = ref('')

const jsonSchema = ref(`{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "title": "Scraper Rule Schema v2",
  "type": "object",
  "required": ["site", "domains", "strategy", "extract"],

  "properties": {
    "site": { "type": "string", "minLength": 1 },

    "domains": {
      "type": "array",
      "items": { "type": "string" },
      "minItems": 1
    },

    "strategy": {
      "type": "string",
      "enum": ["static", "browser", "api", "auto"]
    },

    "entry": {
      "type": "object",
      "properties": {
        "url": { "type": "string", "format": "uri" },
        "method": { "type": "string" },
        "headers": {
          "type": "object",
          "additionalProperties": { "type": "string" }
        }
      },
      "required": ["url"]
    },

    "wait_for": { "type": "string" },

    "api": {
      "type": "object",
      "required": ["steps"],
      "properties": {
        "steps": {
          "type": "array",
          "minItems": 1,
          "items": { "$ref": "#/definitions/apiStep" }
        }
      }
    },

    "extract": {
      "type": "array",
      "minItems": 1,
      "items": { "$ref": "#/definitions/fieldRule" }
    }
  },

  "allOf": [
    {
      "if": { "properties": { "strategy": { "const": "api" } } },
      "then": { "required": ["api"] }
    },
    {
      "if": { "properties": { "strategy": { "enum": ["static", "browser"] } } },
      "then": { "required": ["entry"] }
    },
    {
      "if": { "properties": { "strategy": { "const": "auto" } } },
      "then": {
        "anyOf": [
          { "required": ["api"] },
          { "required": ["entry"] }
        ]
      }
    }
  ],

  "definitions": {
    "apiStep": {
      "type": "object",
      "required": ["id", "request"],
      "properties": {
        "id": {
          "type": "string",
          "pattern": "^[a-zA-Z_][a-zA-Z0-9_]*$"
        },
        "request": {
          "$ref": "#/definitions/apiRequest"
        }
      }
    },

    "apiRequest": {
      "type": "object",
      "required": ["url"],
      "properties": {
        "method": {
          "type": "string"
        },
        "url": { "type": "string" },
        "headers": {
          "type": "object",
          "additionalProperties": { "type": "string" }
        }
      }
    },

    "fieldRule": {
      "type": "object",
      "required": ["name", "type"],
      "properties": {
        "name": {
          "type": "string",
          "pattern": "^[a-zA-Z_][a-zA-Z0-9_]*$"
        },

        "type": {
          "type": "string",
          "enum": ["css", "json"]
        },

        "from": { "type": "string" },

        "selector": { "type": "string" },
        "attr": {
          "type": "array",
          "items": { "type": "string" }
        },

        "path": { "type": "string" },

        "multiple": { "type": "boolean", "default": false },
        "trim": { "type": "boolean", "default": false },

        "regex": { "type": "string" },

        "children": {
          "type": "array",
          "items": { "$ref": "#/definitions/fieldRule" }
        }
      },

      "allOf": [
        {
          "if": { "properties": { "type": { "const": "json" } } },
          "then": { "required": ["path"] }
        }
      ]
    }
  }
}
`)

const jsonSchemaObj = computed(() => {
  try {
    return JSON.parse(jsonSchema.value)
  } catch {
    return undefined
  }
})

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
