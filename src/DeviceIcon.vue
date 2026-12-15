<script setup>
import icons from './device-icons.json'
defineProps({row:Object,size:{type:Number,default:20}})
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
    <path :d="icons[row.icon || row.category] || icons.other"/>
  </svg>
</template>
