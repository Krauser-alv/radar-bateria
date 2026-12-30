<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { Expand, Minimize2, X } from 'lucide-vue-next'

defineProps<{ label: string; close: string; actualSize: string; fitImage: string }>()
const dialog = ref<HTMLDialogElement>()
const closeButton = ref<HTMLButtonElement>()
const expanded = ref(false)
const naturalSize = ref(false)
let opener: HTMLElement | undefined

async function open(trigger: HTMLElement) {
  opener = trigger
  naturalSize.value = false
  expanded.value = true
  await nextTick()
  dialog.value?.showModal()
  closeButton.value?.focus()
}

function closePreview() {
  expanded.value = false
  opener?.focus()
  opener = undefined
}

defineExpose({ open })
</script>

<template>
  <dialog ref="dialog" class="image-dialog" :aria-label="label" @close="closePreview" @click.self="dialog?.close()">
    <template v-if="expanded">
      <div class="dialog-toolbar">
        <button class="button button-quiet" type="button" :aria-pressed="naturalSize" @click="naturalSize = !naturalSize">
          <Minimize2 v-if="naturalSize" :size="17" aria-hidden="true" />
          <Expand v-else :size="17" aria-hidden="true" />
          {{ naturalSize ? fitImage : actualSize }}
        </button>
        <button ref="closeButton" class="icon-button dialog-close" type="button" autofocus :aria-label="close" @click="dialog?.close()">
          <X :size="22" aria-hidden="true" />
        </button>
      </div>
      <div class="dialog-image-scroll" :class="{ 'actual-size': naturalSize }" tabindex="0" :aria-label="label">
        <slot />
      </div>
    </template>
  </dialog>
</template>
