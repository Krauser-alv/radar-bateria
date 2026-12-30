<template>
  <div class="segmented" role="group" :aria-label="label" :style="{'--segments':options.length,'--index':value}">
    <span v-if="value>=0" class="slide" aria-hidden="true"></span>
    <button v-for="[key,text] in options" :key="String(key)" type="button" :aria-pressed="modelValue===key" :disabled="disabled"
      @click="$emit('update:modelValue',key)">{{text}}</button>
  </div>
</template>

<script setup>
import {computed} from 'vue'
const props=defineProps({options:Array, modelValue:[String,Number,Boolean], label:String,disabled:Boolean})
defineEmits(['update:modelValue'])
const value = computed(()=>props.options.findIndex(o=>o[0]===props.modelValue))
</script>
