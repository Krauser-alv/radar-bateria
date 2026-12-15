<script setup>
defineProps({label:String,disabled:Boolean})
const model=defineModel({type:Boolean,required:true})
</script>

<template>
  <button type="button" class="switch" role="switch" :aria-label="label" :aria-checked="model" :disabled="disabled" @click="model=!model"/>
</template>
