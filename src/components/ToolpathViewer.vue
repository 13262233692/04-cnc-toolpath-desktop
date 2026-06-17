<template>
  <div
    ref="containerRef"
    class="toolpath-viewer"
    @mousedown="onMouseDown"
    @mousemove="onMouseMove"
    @mouseup="onMouseUp"
    @mouseleave="onMouseLeave"
    @wheel.prevent="onWheel"
  >
    <canvas ref="canvasRef"></canvas>
    <div class="corner-info" v-if="toolpath.length > 0">
      <div>缩放: {{ (scale * 100).toFixed(0) }}%</div>
      <div>鼠标: X {{ mouseWorld.x.toFixed(2) }} Y {{ mouseWorld.y.toFixed(2) }}</div>
    </div>
    <div class="legend" v-if="toolpath.length > 0">
      <div class="legend-item">
        <span class="legend-line" style="background: #38ef7d;"></span>
        <span>切削进给</span>
      </div>
      <div class="legend-item" v-if="showRapid">
        <span class="legend-line rapid"></span>
        <span>快速移动</span>
      </div>
      <div class="legend-item">
        <span class="legend-dot current"></span>
        <span>当前位置</span>
      </div>
      <div class="legend-item">
        <span class="legend-dot origin"></span>
        <span>原点 (0,0)</span>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted, watch, nextTick } from 'vue'

const props = defineProps({
  toolpath: { type: Array, default: () => [] },
  bounds: { type: Object, default: () => ({ min_x: -100, max_x: 100, min_y: -100, max_y: 100, width: 200, height: 200 }) },
  currentLine: { type: Number, default: -1 },
  showRapid: { type: Boolean, default: true },
  showGrid: { type: Boolean, default: true },
})

const containerRef = ref(null)
const canvasRef = ref(null)
let ctx = null
let dpr = 1

const state = reactive({
  scale: 1,
  offsetX: 0,
  offsetY: 0,
  isDragging: false,
  lastMouseX: 0,
  lastMouseY: 0,
  containerWidth: 0,
  containerHeight: 0,
  mouseWorld: { x: 0, y: 0 },
  currentPointIndex: -1,
})

const scale = ref(1)
const mouseWorld = reactive({ x: 0, y: 0 })

defineExpose({
  fitView,
  resetView,
})

onMounted(() => {
  ctx = canvasRef.value.getContext('2d')
  dpr = window.devicePixelRatio || 1
  setupResize()
  resizeCanvas()
  nextTick(() => {
    fitView()
  })
})

onUnmounted(() => {
  window.removeEventListener('resize', onResize)
})

function setupResize() {
  window.addEventListener('resize', onResize)
}

function onResize() {
  resizeCanvas()
  draw()
}

function resizeCanvas() {
  if (!containerRef.value || !canvasRef.value) return
  const rect = containerRef.value.getBoundingClientRect()
  state.containerWidth = rect.width
  state.containerHeight = rect.height
  canvasRef.value.width = rect.width * dpr
  canvasRef.value.height = rect.height * dpr
  canvasRef.value.style.width = rect.width + 'px'
  canvasRef.value.style.height = rect.height + 'px'
  if (ctx) ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
}

function fitView() {
  if (!props.bounds || props.bounds.width <= 0 || props.bounds.height <= 0) return
  resizeCanvas()
  const w = state.containerWidth
  const h = state.containerHeight
  const padding = 60
  const availW = w - padding * 2
  const availH = h - padding * 2
  const sX = availW / props.bounds.width
  const sY = availH / props.bounds.height
  const newScale = Math.min(sX, sY) * 0.95
  state.scale = newScale
  scale.value = newScale
  const centerX = (props.bounds.min_x + props.bounds.max_x) / 2
  const centerY = (props.bounds.min_y + props.bounds.max_y) / 2
  const screenCx = w / 2
  const screenCy = h / 2
  state.offsetX = screenCx - centerX * newScale
  state.offsetY = screenCy + centerY * newScale
  draw()
}

function resetView() {
  state.scale = 1
  scale.value = 1
  state.offsetX = state.containerWidth / 2
  state.offsetY = state.containerHeight / 2
  draw()
}

function worldToScreen(wx, wy) {
  return {
    x: wx * state.scale + state.offsetX,
    y: -wy * state.scale + state.offsetY,
  }
}

function screenToWorld(sx, sy) {
  return {
    x: (sx - state.offsetX) / state.scale,
    y: (state.offsetY - sy) / state.scale,
  }
}

function onMouseDown(e) {
  state.isDragging = true
  state.lastMouseX = e.clientX
  state.lastMouseY = e.clientY
  const rect = containerRef.value.getBoundingClientRect()
  const mx = e.clientX - rect.left
  const my = e.clientY - rect.top
  const w = screenToWorld(mx, my)
  mouseWorld.x = w.x
  mouseWorld.y = w.y
}

function onMouseMove(e) {
  const rect = containerRef.value.getBoundingClientRect()
  const mx = e.clientX - rect.left
  const my = e.clientY - rect.top
  const w = screenToWorld(mx, my)
  mouseWorld.x = w.x
  mouseWorld.y = w.y

  if (state.isDragging) {
    const dx = e.clientX - state.lastMouseX
    const dy = e.clientY - state.lastMouseY
    state.offsetX += dx
    state.offsetY += dy
    state.lastMouseX = e.clientX
    state.lastMouseY = e.clientY
    draw()
  }
}

function onMouseUp() {
  state.isDragging = false
}

function onMouseLeave() {
  state.isDragging = false
}

function onWheel(e) {
  const rect = containerRef.value.getBoundingClientRect()
  const mx = e.clientX - rect.left
  const my = e.clientY - rect.top
  const before = screenToWorld(mx, my)

  const delta = e.deltaY < 0 ? 1.15 : 0.87
  state.scale = Math.max(0.05, Math.min(500, state.scale * delta))
  scale.value = state.scale

  const after = screenToWorld(mx, my)
  state.offsetX += (after.x - before.x) * state.scale
  state.offsetY -= (after.y - before.y) * state.scale

  draw()
}

function updateCurrentPointIndex() {
  if (props.currentLine < 0 || props.toolpath.length === 0) {
    state.currentPointIndex = -1
    return
  }
  let found = -1
  for (let i = 0; i < props.toolpath.length; i++) {
    if (props.toolpath[i].line_index <= props.currentLine) {
      found = i
    } else {
      break
    }
  }
  state.currentPointIndex = found
}

watch(() => props.currentLine, () => {
  updateCurrentPointIndex()
  draw()
})

watch([() => props.toolpath, () => props.showRapid, () => props.showGrid], () => {
  updateCurrentPointIndex()
  draw()
}, { deep: true })

function draw() {
  if (!ctx) return
  const w = state.containerWidth
  const h = state.containerHeight
  ctx.clearRect(0, 0, w, h)
  ctx.fillStyle = '#0d1b2a'
  ctx.fillRect(0, 0, w, h)

  if (props.showGrid) drawGrid()
  drawAxes()
  drawOrigin()
  drawToolpath()
  drawCurrentPoint()
}

function drawGrid() {
  if (!props.bounds || props.bounds.width <= 0) return
  const range = Math.max(props.bounds.width, props.bounds.height, 1)
  let gridStep = Math.pow(10, Math.floor(Math.log10(range / 5)))
  if (range / gridStep > 20) gridStep *= 2
  if (range / gridStep < 5) gridStep /= 2

  const w = state.containerWidth
  const h = state.containerHeight

  ctx.strokeStyle = 'rgba(255, 255, 255, 0.04)'
  ctx.lineWidth = 1

  const startX = Math.floor(screenToWorld(0, 0).x / gridStep) * gridStep
  const endX = Math.ceil(screenToWorld(w, 0).x / gridStep) * gridStep
  for (let x = startX; x <= endX; x += gridStep) {
    const s1 = worldToScreen(x, screenToWorld(0, 0).y)
    const s2 = worldToScreen(x, screenToWorld(0, h).y)
    ctx.beginPath()
    ctx.moveTo(s1.x, s1.y)
    ctx.lineTo(s2.x, s2.y)
    ctx.stroke()
  }

  const startY = Math.floor(screenToWorld(0, h).y / gridStep) * gridStep
  const endY = Math.ceil(screenToWorld(0, 0).y / gridStep) * gridStep
  for (let y = startY; y <= endY; y += gridStep) {
    const s1 = worldToScreen(screenToWorld(0, 0).x, y)
    const s2 = worldToScreen(screenToWorld(w, 0).x, y)
    ctx.beginPath()
    ctx.moveTo(s1.x, s1.y)
    ctx.lineTo(s2.x, s2.y)
    ctx.stroke()
  }

  ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)'
  ctx.lineWidth = 1
  const zeroX = worldToScreen(0, 0)
  const zeroY = worldToScreen(0, 0)
  if (zeroX.x >= 0 && zeroX.x <= w) {
    ctx.beginPath()
    ctx.moveTo(zeroX.x, 0)
    ctx.lineTo(zeroX.x, h)
    ctx.stroke()
  }
  if (zeroY.y >= 0 && zeroY.y <= h) {
    ctx.beginPath()
    ctx.moveTo(0, zeroY.y)
    ctx.lineTo(w, zeroY.y)
    ctx.stroke()
  }

  ctx.fillStyle = 'rgba(160, 160, 160, 0.5)'
  ctx.font = '10px monospace'
  for (let x = startX; x <= endX; x += gridStep) {
    const s = worldToScreen(x, 0)
    const labelY = Math.min(Math.max(s.y + 14, 14), h - 4)
    if (x !== 0) {
      ctx.fillText(formatNum(x, gridStep), s.x + 2, labelY)
    }
  }
  for (let y = startY; y <= endY; y += gridStep) {
    const s = worldToScreen(0, y)
    const labelX = Math.min(Math.max(s.x + 4, 4), w - 30)
    if (y !== 0) {
      ctx.fillText(formatNum(y, gridStep), labelX, s.y - 2)
    }
  }
}

function formatNum(n, step) {
  if (step >= 1) return n.toFixed(0)
  if (step >= 0.1) return n.toFixed(1)
  if (step >= 0.01) return n.toFixed(2)
  return n.toFixed(3)
}

function drawAxes() {
  const w = state.containerWidth
  const h = state.containerHeight

  ctx.lineWidth = 1.5

  const xStart = worldToScreen(screenToWorld(0, state.offsetY).x, 0)
  const xEnd = worldToScreen(screenToWorld(w, state.offsetY).x, 0)
  ctx.strokeStyle = 'rgba(233, 69, 96, 0.5)'
  ctx.beginPath()
  ctx.moveTo(xStart.x, xStart.y)
  ctx.lineTo(xEnd.x, xEnd.y)
  ctx.stroke()
  ctx.fillStyle = '#e94560'
  ctx.font = 'bold 12px sans-serif'
  ctx.fillText('X', xEnd.x - 14, xEnd.y - 6)

  const yStart = worldToScreen(0, screenToWorld(state.offsetX, h).y)
  const yEnd = worldToScreen(0, screenToWorld(state.offsetX, 0).y)
  ctx.strokeStyle = 'rgba(56, 239, 125, 0.5)'
  ctx.beginPath()
  ctx.moveTo(yStart.x, yStart.y)
  ctx.lineTo(yEnd.x, yEnd.y)
  ctx.stroke()
  ctx.fillStyle = '#38ef7d'
  ctx.fillText('Y', yEnd.x + 6, yEnd.y + 10)
}

function drawOrigin() {
  const s = worldToScreen(0, 0)
  ctx.beginPath()
  ctx.arc(s.x, s.y, 5, 0, Math.PI * 2)
  ctx.fillStyle = '#ffeb3b'
  ctx.fill()
  ctx.strokeStyle = 'rgba(0,0,0,0.5)'
  ctx.lineWidth = 1
  ctx.stroke()

  ctx.fillStyle = 'rgba(255, 235, 59, 0.8)'
  ctx.font = '10px monospace'
  ctx.fillText('O', s.x + 7, s.y - 7)
}

function drawToolpath() {
  if (!props.toolpath || props.toolpath.length < 2) return

  const cutLimit = state.currentPointIndex >= 0 ? state.currentPointIndex : props.toolpath.length - 1

  ctx.lineCap = 'round'
  ctx.lineJoin = 'round'

  ctx.strokeStyle = 'rgba(56, 239, 125, 0.9)'
  ctx.lineWidth = 2
  drawSegment(0, cutLimit, false)

  if (props.showRapid) {
    ctx.strokeStyle = 'rgba(255, 152, 0, 0.6)'
    ctx.lineWidth = 1
    ctx.setLineDash([4, 4])
    drawSegment(0, cutLimit, true)
    ctx.setLineDash([])
  }

  if (cutLimit < props.toolpath.length - 1) {
    ctx.strokeStyle = 'rgba(56, 239, 125, 0.25)'
    ctx.lineWidth = 1.5
    drawSegment(cutLimit, props.toolpath.length - 1, false)

    if (props.showRapid) {
      ctx.strokeStyle = 'rgba(255, 152, 0, 0.2)'
      ctx.lineWidth = 1
      ctx.setLineDash([3, 3])
      drawSegment(cutLimit, props.toolpath.length - 1, true)
      ctx.setLineDash([])
    }
  }
}

function drawSegment(startIdx, endIdx, wantRapid) {
  if (startIdx < 0) startIdx = 0
  if (endIdx >= props.toolpath.length) endIdx = props.toolpath.length - 1
  if (endIdx <= startIdx) return

  let started = false
  for (let i = startIdx; i < endIdx; i++) {
    const p1 = props.toolpath[i]
    const p2 = props.toolpath[i + 1]
    const isRapid = p2.is_rapid
    if (isRapid !== wantRapid) {
      started = false
      continue
    }
    const s1 = worldToScreen(p1.x, p1.y)
    const s2 = worldToScreen(p2.x, p2.y)
    if (!started) {
      ctx.beginPath()
      ctx.moveTo(s1.x, s1.y)
      started = true
    }
    ctx.lineTo(s2.x, s2.y)
  }
  ctx.stroke()
}

function drawCurrentPoint() {
  if (state.currentPointIndex < 0 || state.currentPointIndex >= props.toolpath.length) return
  const p = props.toolpath[state.currentPointIndex]
  const s = worldToScreen(p.x, p.y)

  ctx.beginPath()
  ctx.arc(s.x, s.y, 10 * Math.max(0.5, 1 / state.scale), 0, Math.PI * 2)
  ctx.fillStyle = 'rgba(233, 69, 96, 0.2)'
  ctx.fill()

  ctx.beginPath()
  ctx.arc(s.x, s.y, 5 * Math.max(0.5, 1 / state.scale), 0, Math.PI * 2)
  ctx.fillStyle = '#e94560'
  ctx.fill()
  ctx.strokeStyle = '#fff'
  ctx.lineWidth = 1.5
  ctx.stroke()

  ctx.fillStyle = '#e94560'
  ctx.font = 'bold 11px monospace'
  ctx.fillText(
    `(${p.x.toFixed(2)}, ${p.y.toFixed(2)}, ${p.z.toFixed(2)})`,
    s.x + 10,
    s.y - 10
  )
}
</script>

<style scoped>
.toolpath-viewer {
  width: 100%;
  height: 100%;
  position: relative;
  overflow: hidden;
  cursor: grab;
  background: #0d1b2a;
}

.toolpath-viewer:active {
  cursor: grabbing;
}

canvas {
  display: block;
  width: 100%;
  height: 100%;
}

.corner-info {
  position: absolute;
  top: 10px;
  left: 10px;
  background: rgba(22, 33, 62, 0.85);
  backdrop-filter: blur(4px);
  padding: 8px 12px;
  border-radius: 6px;
  font-size: 12px;
  font-family: monospace;
  color: #a0a0a0;
  line-height: 1.6;
  border: 1px solid rgba(15, 52, 96, 0.5);
}

.legend {
  position: absolute;
  bottom: 10px;
  right: 10px;
  background: rgba(22, 33, 62, 0.85);
  backdrop-filter: blur(4px);
  padding: 10px 14px;
  border-radius: 6px;
  font-size: 12px;
  color: #a0a0a0;
  line-height: 1.8;
  border: 1px solid rgba(15, 52, 96, 0.5);
}

.legend-item {
  display: flex;
  align-items: center;
  gap: 8px;
}

.legend-line {
  width: 24px;
  height: 3px;
  border-radius: 2px;
  display: inline-block;
}

.legend-line.rapid {
  background: repeating-linear-gradient(
    to right,
    #ff9800,
    #ff9800 4px,
    transparent 4px,
    transparent 8px
  );
  height: 3px;
}

.legend-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  display: inline-block;
}

.legend-dot.current {
  background: #e94560;
  border: 1.5px solid #fff;
}

.legend-dot.origin {
  background: #ffeb3b;
}
</style>
