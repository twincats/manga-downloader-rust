<script setup lang="ts">
import type { Component } from 'vue'
import { h, ref } from 'vue'
import { useRouter } from 'vue-router'
import { darkTheme, NIcon } from 'naive-ui'
import { Home, Settings, Download } from '@vicons/ionicons5'

function renderIcon(icon: Component) {
  return () => h(NIcon, null, { default: () => h(icon) })
}

const router = useRouter()
const currentKey = ref('home')
const options = [
  {
    label: 'Home',
    key: 'home',
    icon: renderIcon(Home),
  },
  {
    label: 'Download',
    key: 'download',
    icon: renderIcon(Download),
  },
  {
    label: 'Settings',
    key: 'settings',
    icon: renderIcon(Settings),
  },
]

const sidebarCollapsed = ref(true)

function handleMenuSelect(key: string) {
  if (key === 'home') {
    router.push('/')
  } else if (key === 'settings') {
    router.push('/settings')
  } else if (key === 'download') {
    router.push('/download')
  }
}
</script>

<template>
  <div>
    <n-config-provider :theme="darkTheme">
      <n-global-style />
      <n-message-provider>
        <n-layout style="height: 100vh">
          <n-layout-header bordered>
            <n-menu
              mode="horizontal"
              v-model:value="currentKey"
              :options="options"
              @update:value="handleMenuSelect"
            />
          </n-layout-header>
          <n-layout
            position="absolute"
            style="top: 44px; bottom: 32px"
            has-sider
          >
            <n-layout-sider
              content-style="padding: 24px;"
              collapse-mode="width"
              :collapsed-width="0"
              :width="140"
              :native-scrollbar="false"
              v-model:collapsed="sidebarCollapsed"
              show-trigger="arrow-circle"
              bordered
            >
              <div>SLIDER</div>
            </n-layout-sider>
            <n-layout content-style="padding: 24px;" :native-scrollbar="false">
              <router-view></router-view>
            </n-layout>
          </n-layout>
          <n-layout-footer
            position="absolute"
            style="height: 32px; padding: 5px 24px"
            bordered
          >
            Footer
          </n-layout-footer>
        </n-layout>
      </n-message-provider>
    </n-config-provider>
  </div>
</template>

<style scoped>
.logo.vite:hover {
  filter: drop-shadow(0 0 2em #747bff);
}

.logo.vue:hover {
  filter: drop-shadow(0 0 2em #249b73);
}
</style>
<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  font-size: 16px;
  line-height: 24px;
  font-weight: 400;

  color: #f6f6f6;
  background-color: #121212;

  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
}

.container {
  margin: 0;
  padding-top: 2vh;
  display: flex;
  flex-direction: column;
  justify-content: center;
  text-align: center;
}

.logo {
  height: 6em;
  padding: 1.5em;
  will-change: filter;
  transition: 0.75s;
}

.logo.tauri:hover {
  filter: drop-shadow(0 0 2em #24c8db);
}

.row {
  display: flex;
  justify-content: center;
}

a {
  font-weight: 500;
  color: #646cff;
  text-decoration: inherit;
}

a:hover {
  color: #535bf2;
}

h1 {
  text-align: center;
}

input,
button {
  border-radius: 8px;
  border: 1px solid transparent;
  padding: 0.6em 1.2em;
  font-size: 1em;
  font-weight: 500;
  font-family: inherit;
  color: #0f0f0f;
  background-color: #ffffff;
  transition: border-color 0.25s;
  box-shadow: 0 2px 2px rgba(0, 0, 0, 0.2);
}

button {
  cursor: pointer;
}

button:hover {
  border-color: #396cd8;
}
button:active {
  border-color: #396cd8;
  background-color: #e8e8e8;
}

input,
button {
  outline: none;
}

#greet-input {
  margin-right: 5px;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #f6f6f6;
    background-color: #121212;
  }

  a:hover {
    color: #24c8db;
  }

  input,
  button {
    color: #ffffff;
    background-color: #0f0f0f98;
  }
  button:active {
    background-color: #0f0f0f69;
  }
}
</style>
