<template>
  <div class="code-editor-container">
    <div class="editor-header">
      <div class="editor-title">
        <span>📝 G 代码编辑器</span>
      </div>
      <div class="editor-stats" v-if="lines.length > 0">
        <span>共 {{ totalLines }} 行</span>
      </div>
    </div>

    <div class="editor-wrapper" ref="wrapperRef" @scroll="onScroll">
      <div class="line-numbers" ref="lineNumbersRef">
        <div
          v-for="line in displayLines"
          :key="line.index"
          class="line-num"
          :class="{
            'current-line': currentLine === line.index,
            'past-line': currentLine > line.index && currentLine !== -1,
            'future-line': currentLine < line.index && currentLine !== -1,
          }"
          @click="handleLineClick(line.index)"
        >
          {{ line.index + 1 }}
        </div>
      </div>

      <div class="code-content" ref="codeContentRef">
        <div
          v-for="line in displayLines"
          :key="line.index"
          class="code-line"
          :class="{
            'current-line': currentLine === line.index,
            'past-line': currentLine > line.index && currentLine !== -1,
            'future-line': currentLine < line.index && currentLine !== -1,
            'is-comment': line.is_comment,
            'is-empty': line.is_empty,
            'has-command': line.command,
          }"
          :data-line-index="line.index"
          @click="handleLineClick(line.index)"
        >
          <span
            v-for="(part, pIdx) in highlightLine(line)"
            :key="pIdx"
            :class="part.class"
          >{{ part.text }}</span>
          <span v-if="line.cleaned === '' && !line.is_empty">{{ line.raw }}</span>
        </div>
      </div>

      <div class="scroll-sentinel" ref="sentinelRef" style="height: 1px;"></div>
    </div>

    <div class="editor-footer" v-if="currentLine >= 0">
      <span class="footer-current">▶ 正在执行: L{{ currentLine + 1 }}</span>
      <span class="footer-content" v-if="lines[currentLine]">
        {{ lines[currentLine].raw }}
      </span>
    </div>
  </div>
</template>

<script setup>
import { ref, computed, watch, onMounted, nextTick } from 'vue'

const props = defineProps({
  lines: { type: Array, default: () => [] },
  currentLine: { type: Number, default: -1 },
  rawText: { type: String, default: '' },
})

const emit = defineEmits(['line-click'])

const wrapperRef = ref(null)
const lineNumbersRef = ref(null)
const codeContentRef = ref(null)
const sentinelRef = ref(null)

const VIRTUAL_BUFFER = 80
const LINE_HEIGHT = 24
const containerHeight = ref(600)
const scrollTop = ref(0)

const totalLines = computed(() => props.lines.length)

const startIdx = computed(() => Math.max(0, Math.floor(scrollTop.value / LINE_HEIGHT) - VIRTUAL_BUFFER))
const endIdx = computed(() => Math.min(props.lines.length, Math.ceil((scrollTop.value + containerHeight.value) / LINE_HEIGHT) + VIRTUAL_BUFFER))

const displayLines = computed(() => {
  return props.lines.slice(startIdx.value, endIdx.value)
})

function highlightLine(line) {
  if (!line.cleaned) return [{ text: '', class: '' }]
  const parts = []
  const text = line.cleaned
  let i = 0
  while (i < text.length) {
    const c = text[i]
    if (c === 'G' || c === 'M') {
      let num = ''
      let j = i + 1
      while (j < text.length && /[0-9.]/.test(text[j])) {
        num += text[j]
        j++
      }
      if (num) {
        parts.push({ text: c + num, class: `token token-${c.toLowerCase()}${num}` })
        i = j
        continue
      }
    }
    if ('XYZIJJKFSTRPQABC'.includes(c)) {
      let num = ''
      let j = i + 1
      while (j < text.length && /[0-9.\-+]/.test(text[j])) {
        num += text[j]
        j++
      }
      if (num) {
        parts.push({ text: c, class: 'token token-param' })
        parts.push({ text: num, class: 'token token-number' })
        i = j
        continue
      }
    }
    parts.push({ text: c, class: '' })
    i++
  }
  return parts
}

function handleLineClick(idx) {
  emit('line-click', idx)
}

function onScroll(e) {
  scrollTop.value = e.target.scrollTop
}

function scrollToLine(idx) {
  if (!wrapperRef.value || idx < 0) return
  const target = idx * LINE_HEIGHT
  const viewTop = scrollTop.value
  const viewBottom = scrollTop.value + containerHeight.value
  const padding = LINE_HEIGHT * 4
  if (target < viewTop + padding || target > viewBottom - padding) {
    const newTop = Math.max(0, target - containerHeight.value / 2 + LINE_HEIGHT)
    wrapperRef.value.scrollTop = newTop
    scrollTop.value = newTop
  }
}

watch(() => props.currentLine, (newVal) => {
  if (newVal >= 0) {
    nextTick(() => scrollToLine(newVal))
  }
})

onMounted(() => {
  const updateHeight = () => {
    if (wrapperRef.value) {
      containerHeight.value = wrapperRef.value.clientHeight
    }
  }
  updateHeight()
  window.addEventListener('resize', updateHeight)
  const observer = new ResizeObserver(updateHeight)
  if (wrapperRef.value) observer.observe(wrapperRef.value)
})
</script>

<style scoped>
.code-editor-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #0f1626;
  overflow: hidden;
}

.editor-header {
  height: 40px;
  background: #16213e;
  border-bottom: 1px solid #0f3460;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 14px;
  flex-shrink: 0;
}

.editor-title {
  font-size: 13px;
  font-weight: 500;
  color: #e0e0e0;
}

.editor-stats {
  font-size: 11px;
  color: #a0a0a0;
  font-family: monospace;
}

.editor-wrapper {
  flex: 1;
  overflow: auto;
  position: relative;
  background: #0f1626;
}

.line-numbers {
  position: absolute;
  left: 0;
  top: 0;
  width: 50px;
  background: #0a1018;
  border-right: 1px solid #0f3460;
  user-select: none;
  padding-top: 8px;
  padding-bottom: 8px;
  min-height: 100%;
}

.code-content {
  position: absolute;
  left: 50px;
  right: 0;
  top: 0;
  padding: 8px 12px 8px 14px;
  font-family: 'Consolas', 'Monaco', 'Courier New', monospace;
  font-size: 13px;
  line-height: 24px;
  white-space: pre;
  min-height: 100%;
  overflow-x: auto;
}

.line-num {
  display: block;
  height: 24px;
  line-height: 24px;
  text-align: right;
  padding-right: 10px;
  font-size: 12px;
  font-family: 'Consolas', monospace;
  color: #506176;
  cursor: pointer;
  transition: all 0.15s;
}

.line-num:hover {
  color: #e94560;
  background: rgba(233, 69, 96, 0.1);
}

.line-num.current-line {
  color: #fff;
  background: linear-gradient(90deg, rgba(233, 69, 96, 0.3), rgba(233, 69, 96, 0.1));
  font-weight: bold;
  box-shadow: inset 3px 0 0 #e94560;
}

.line-num.past-line {
  color: #38ef7d;
}

.code-line {
  height: 24px;
  line-height: 24px;
  cursor: pointer;
  padding: 0 6px;
  border-radius: 3px;
  margin: 0 -6px;
  transition: background 0.1s;
  color: #cfd8e3;
  display: block;
}

.code-line:hover {
  background: rgba(255, 255, 255, 0.04);
}

.code-line.current-line {
  background: linear-gradient(90deg, rgba(233, 69, 96, 0.25), rgba(233, 69, 96, 0.08));
  color: #fff;
  font-weight: 500;
  border-radius: 3px;
  animation: pulse-glow 1.5s ease-in-out infinite;
}

@keyframes pulse-glow {
  0%, 100% { box-shadow: inset 3px 0 0 #e94560; }
  50% { box-shadow: inset 3px 0 0 #e94560, 0 0 12px rgba(233, 69, 96, 0.2); }
}

.code-line.past-line {
  opacity: 0.6;
}

.code-line.is-comment {
  color: #6a7c92;
  font-style: italic;
}

.code-line.is-empty {
  opacity: 0.3;
}

.token-g {
  color: #ff79c6;
  font-weight: bold;
}

.token-m {
  color: #bd93f9;
  font-weight: bold;
}

.token-g0, .token-g00 {
  color: #ff9800;
  font-weight: bold;
}

.token-g1, .token-g01,
.token-g2, .token-g02,
.token-g3, .token-g03 {
  color: #38ef7d;
  font-weight: bold;
}

.token-param {
  color: #8be9fd;
  font-weight: 500;
}

.token-number {
  color: #f1fa8c;
}

.editor-footer {
  height: 36px;
  background: linear-gradient(90deg, #16213e, #0f3460);
  border-top: 1px solid #e94560;
  display: flex;
  align-items: center;
  padding: 0 14px;
  gap: 12px;
  flex-shrink: 0;
}

.footer-current {
  color: #e94560;
  font-size: 12px;
  font-weight: 600;
  animation: blink 1s ease-in-out infinite;
}

@keyframes blink {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.footer-content {
  color: #e0e0e0;
  font-size: 12px;
  font-family: 'Consolas', monospace;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  flex: 1;
}
</style>
