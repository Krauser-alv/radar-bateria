<script setup>
defineProps({variant:{type:String,default:'bolt'},size:{type:Number,default:24}})
</script>

<template>
  <svg xmlns="http://www.w3.org/2000/svg" :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <template v-if="variant==='rings'">
      <circle cx="12" cy="12" r="8.7" opacity=".58"/><circle cx="12" cy="12" r="5"/>
      <path d="m12 12 6.2-6.2"/><circle cx="12" cy="12" r="1.1" fill="currentColor"/>
    </template>
    <template v-else-if="variant==='sweep'">
      <rect x="3" y="6.5" width="16.5" height="11" rx="2.3"/><path d="M21.5 10v4M6 10v4m3-4v4m2 1 5.5-6"/>
    </template>
    <template v-else-if="variant==='hex'">
      <path d="m12 2.8 8 4.6v9.2l-8 4.6-8-4.6V7.4z"/><path d="m13 7.8-3.9 4.8h3l-1.1 3.6 4-4.9h-3z" fill="currentColor" stroke="none"/>
    </template>
    <template v-else>
      <path d="M12 3.2a8.8 8.8 0 1 1-8.4 6.2"/><path d="M7 4.7a8.8 8.8 0 0 1 2.2-1" opacity=".5"/>
      <path d="m13.4 6.9-4.8 5.8h3.6l-1.2 4.4 4.7-5.9h-3.5z" fill="currentColor" stroke="none"/>
    </template>
  </svg>
</template>
