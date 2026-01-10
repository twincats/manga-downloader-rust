<template>
  <div class="example">
    <h1>PAGE {{ msg }}</h1>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'

// reactive state
const msg = ref<string>('NOT FOUND')
</script>

<style scoped>
.example {
  font-family: Avenir, Helvetica, Arial, sans-serif;
  text-align: center;
  color: #2c3e50;
  margin-top: 60px;
}
</style>
