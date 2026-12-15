<script setup>
defineProps({title:String,hint:String,disabled:Boolean})
</script>

<template>
  <div class="settings-row" :class="{'row-disabled':disabled}">
    <div class="settings-label">
      <strong>{{title}}</strong>
      <small v-if="hint">{{hint}}</small>
    </div>
    <div class="setting-control"><slot/></div>
  </div>
</template>
