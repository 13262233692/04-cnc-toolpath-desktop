<template>
  <div class="app-container">
    <header class="app-header">
      <div class="header-left">
        <div class="logo">
          <span class="logo-icon">⚙</span>
          <span class="logo-text">CNC Toolpath Controller</span>
        </div>
      </div>
      <div class="header-center">
        <div class="toolbar">
          <button class="btn btn-primary" @click="openFile">
            <span class="btn-icon">📂</span> 打开 G 代码
          </button>
          <button class="btn" :class="{ 'btn-success': isPortOpen, 'btn-default': !isPortOpen }" @click="refreshPorts">
            <span class="btn-icon">🔄</span> 刷新端口
          </button>
          <button
            class="btn mode-switch"
            :class="{ 'btn-accent': rightMode === 'fiveaxis' }"
            @click="rightMode = rightMode === 'editor' ? 'fiveaxis' : 'editor'"
          >
            <span class="btn-icon">{{ rightMode === 'editor' ? '🔀' : '📝' }}</span>
            {{ rightMode === 'editor' ? '切换到五轴后处理' : '切换到代码编辑器' }}
          </button>
        </div>
      </div>
      <div class="header-right">
        <div class="status-bar">
          <span class="status-item">
            <span class="status-dot" :class="{ active: isPortOpen }"></span>
            {{ isPortOpen ? '串口已连接' : '串口未连接' }}
          </span>
          <span class="status-item" v-if="fileInfo.name">
            <span class="status-label">📄</span>
            {{ fileInfo.name }}
          </span>
        </div>
      </div>
    </header>

    <main class="app-main">
      <aside class="sidebar-left">
        <SerialPanel
          :ports="serialPorts"
          :config="serialConfig"
          :is-open="isPortOpen"
          @update:config="updateSerialConfig"
          @open-port="openSerialPort"
          @close-port="closeSerialPort"
          @start-send="startSend"
          @pause-send="pauseSend"
          @resume-send="resumeSend"
          @stop-send="stopSend"
          :is-sending="isSending"
          :is-paused="isPaused"
          :delay="sendDelay"
          @update:delay="updateDelay"
          :status="serialStatus"
          @update:timeout="updateTimeout"
        />
      </aside>

      <section class="center-panel">
        <div class="viewer-header">
          <div class="viewer-title">
            <span>🗺 刀具轨迹预览</span>
          </div>
          <div class="viewer-controls">
            <button class="mini-btn" @click="toolpathViewer.fitView">
              <span>⤢</span> 适应视图
            </button>
            <button class="mini-btn" @click="toolpathViewer.resetView">
              <span>🏠</span> 重置
            </button>
            <label class="toggle">
              <input type="checkbox" v-model="showRapid" />
              <span>显示快速移动</span>
            </label>
            <label class="toggle">
              <input type="checkbox" v-model="showGrid" />
              <span>显示网格</span>
            </label>
          </div>
        </div>
        <ToolpathViewer
          ref="toolpathViewer"
          :toolpath="toolpath"
          :bounds="bounds"
          :current-line="currentLine"
          :show-rapid="showRapid"
          :show-grid="showGrid"
          class="viewer-canvas"
        />
        <div class="viewer-footer" v-if="bounds.width > 0">
          <span>X: [{{ bounds.min_x.toFixed(2) }}, {{ bounds.max_x.toFixed(2) }}]</span>
          <span>Y: [{{ bounds.min_y.toFixed(2) }}, {{ bounds.max_y.toFixed(2) }}]</span>
          <span>Z: [{{ bounds.min_z.toFixed(2) }}, {{ bounds.max_z.toFixed(2) }}]</span>
          <span>尺寸: {{ bounds.width.toFixed(2) }} × {{ bounds.height.toFixed(2) }} mm</span>
          <span>轨迹点数: {{ toolpath.length }}</span>
        </div>
      </section>

      <aside class="sidebar-right">
        <CodeEditor
          v-show="rightMode === 'editor'"
          :lines="gcodeLines"
          :current-line="currentLine"
          :raw-text="rawGcodeText"
          @line-click="onLineClick"
          ref="codeEditor"
        />
        <FiveAxisPanel
          v-show="rightMode === 'fiveaxis'"
          :gcode-lines="gcodeLines"
          :is-port-open="isPortOpen"
          @send-fiveaxis="sendFiveAxisLines"
          @config-updated="onMachineConfigUpdated"
          class="fiveaxis-wrap"
        />
      </aside>
    </main>

    <footer class="app-footer">
      <div class="footer-left">
        <span v-if="toolpath.length > 0">
          进度: {{ currentLine + 1 }} / {{ totalLines }}
          <div class="progress-bar">
            <div
              class="progress-fill"
              :style="{ width: totalLines > 0 ? ((currentLine + 1) / totalLines * 100) + '%' : '0%' }"
            ></div>
          </div>
        </span>
      </div>
      <div class="footer-right">
        <span>工业 CNC 控制软件 v0.1.0</span>
      </div>
    </footer>
  </div>
</template>

<script setup>
import { ref, reactive, onMounted, onUnmounted, computed, watch, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/tauri'
import { open } from '@tauri-apps/api/dialog'
import { listen } from '@tauri-apps/api/event'
import ToolpathViewer from './components/ToolpathViewer.vue'
import CodeEditor from './components/CodeEditor.vue'
import SerialPanel from './components/SerialPanel.vue'
import FiveAxisPanel from './components/FiveAxisPanel.vue'

const isPortOpen = ref(false)
const isSending = ref(false)
const isPaused = ref(false)
const showRapid = ref(true)
const showGrid = ref(true)
const sendDelay = ref(50)
const sendTimeout = ref(5000)
const currentLine = ref(-1)
const rightMode = ref('editor')

const serialStatus = reactive({
  event_type: '',
  connection_state: 'disconnected',
  flow_state: 'idle',
  queue_size: 0,
  queue_capacity: 500,
  window_size: 1,
  in_flight: 0,
  current_line: 0,
  total_lines: 0,
  last_ack: null,
  last_error: null,
  ok_count: 0,
  error_count: 0,
  retry_count: 0,
})

const serialPorts = ref([])
const serialConfig = reactive({
  port_name: '',
  baud_rate: 115200,
  data_bits: 8,
  stop_bits: 1,
  parity: 'None',
})

const fileInfo = reactive({
  name: '',
  path: '',
})

const gcodeLines = ref([])
const toolpath = ref([])
const rawGcodeText = ref('')
const bounds = reactive({
  min_x: 0,
  max_x: 0,
  min_y: 0,
  max_y: 0,
  min_z: 0,
  max_z: 0,
  width: 0,
  height: 0,
})

const toolpathViewer = ref(null)
const codeEditor = ref(null)

const totalLines = computed(() => gcodeLines.value.length)

let unlistenProgress = null
let unlistenStatus = null

onMounted(async () => {
  await refreshPorts()
  unlistenProgress = await listen('line-progress', (event) => {
    const data = event.payload
    currentLine.value = data.line_index
    isSending.value = true
  })
  unlistenStatus = await listen('serial-status', (event) => {
    const data = event.payload
    Object.assign(serialStatus, data)
    isPortOpen.value = data.connection_state === 'connected'
    if (data.flow_state === 'sending') {
      isSending.value = true
      isPaused.value = false
    } else if (data.flow_state === 'paused') {
      isSending.value = true
      isPaused.value = true
    } else {
      isSending.value = false
      isPaused.value = false
    }
  })
})

onUnmounted(() => {
  if (unlistenProgress) unlistenProgress()
  if (unlistenStatus) unlistenStatus()
})

async function refreshPorts() {
  try {
    const ports = await invoke('list_serial_ports')
    serialPorts.value = ports
    if (ports.length > 0 && !serialConfig.port_name) {
      serialConfig.port_name = ports[0].name
    }
  } catch (e) {
    console.error('刷新串口列表失败:', e)
  }
}

function updateSerialConfig(key, value) {
  serialConfig[key] = value
}

async function openSerialPort() {
  try {
    await invoke('open_serial_port', { config: { ...serialConfig } })
    isPortOpen.value = true
  } catch (e) {
    alert('打开串口失败: ' + e)
  }
}

async function closeSerialPort() {
  try {
    await invoke('close_serial_port')
    isPortOpen.value = false
    isSending.value = false
    isPaused.value = false
  } catch (e) {
    console.error(e)
  }
}

async function openFile() {
  try {
    const selected = await open({
      multiple: false,
      filters: [
        { name: 'G-Code 文件', extensions: ['nc', 'gcode', 'ngc', 'tap', 'cnc', 'txt'] },
        { name: '所有文件', extensions: ['*'] },
      ],
    })
    if (!selected) return
    const path = Array.isArray(selected) ? selected[0] : selected
    fileInfo.path = path
    fileInfo.name = path.split(/[\\/]/).pop()
    const result = await invoke('parse_gcode_file', { path })
    applyParseResult(result)
  } catch (e) {
    alert('加载 G 代码失败: ' + e)
  }
}

function applyParseResult(result) {
  gcodeLines.value = result.lines || []
  toolpath.value = result.toolpath || []
  rawGcodeText.value = gcodeLines.value.map(l => l.raw).join('\n')
  if (result.bounds) {
    Object.assign(bounds, result.bounds)
  }
  currentLine.value = -1
  nextTick(() => {
    if (toolpathViewer.value) {
      toolpathViewer.value.fitView()
    }
  })
}

function updateDelay(val) {
  sendDelay.value = val
}

function updateTimeout(val) {
  sendTimeout.value = val
}

async function startSend() {
  if (gcodeLines.value.length === 0) {
    alert('请先加载 G 代码文件')
    return
  }
  if (!isPortOpen.value) {
    alert('请先连接串口')
    return
  }
  try {
    currentLine.value = -1
    isSending.value = true
    isPaused.value = false
    await invoke('send_gcode_stream', {
      lines: gcodeLines.value,
      delayMs: sendDelay.value,
      startLine: currentLine.value + 1,
    })
  } catch (e) {
    alert('发送失败: ' + e)
    isSending.value = false
  }
}

async function pauseSend() {
  try {
    await invoke('pause_sending')
    isPaused.value = true
  } catch (e) {
    console.error(e)
  }
}

async function resumeSend() {
  try {
    await invoke('resume_sending')
    isPaused.value = false
  } catch (e) {
    console.error(e)
  }
}

async function stopSend() {
  try {
    await invoke('stop_sending')
    isSending.value = false
    isPaused.value = false
  } catch (e) {
    console.error(e)
  }
}

function onLineClick(lineIndex) {
  currentLine.value = lineIndex
}

async function sendFiveAxisLines(fiveAxisLines) {
  if (!isPortOpen.value) {
    alert('请先连接串口')
    return
  }
  try {
    currentLine.value = -1
    isSending.value = true
    isPaused.value = false
    await invoke('send_gcode_stream', {
      lines: fiveAxisLines,
      delayMs: sendDelay.value,
      startLine: currentLine.value + 1,
    })
  } catch (e) {
    alert('发送五轴 G 代码失败: ' + e)
    isSending.value = false
  }
}

function onMachineConfigUpdated(cfg) {
  console.log('机床参数已更新:', cfg)
}

watch(currentLine, (newVal) => {
  if (newVal >= totalLines.value - 1) {
    isSending.value = false
    isPaused.value = false
  }
})
</script>

<style scoped>
.app-container {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.app-header {
  height: 60px;
  background: #16213e;
  border-bottom: 2px solid #0f3460;
  display: flex;
  align-items: center;
  padding: 0 20px;
  gap: 20px;
  flex-shrink: 0;
}

.header-left, .header-center, .header-right {
  display: flex;
  align-items: center;
}

.header-center {
  flex: 1;
  justify-content: center;
}

.header-right {
  justify-content: flex-end;
}

.logo {
  display: flex;
  align-items: center;
  gap: 10px;
}

.logo-icon {
  font-size: 24px;
  color: #e94560;
}

.logo-text {
  font-size: 18px;
  font-weight: 600;
  background: linear-gradient(90deg, #e94560, #ff7e5f);
  -webkit-background-clip: text;
  background-clip: text;
  -webkit-text-fill-color: transparent;
}

.toolbar {
  display: flex;
  gap: 10px;
}

.btn {
  padding: 8px 16px;
  border-radius: 6px;
  font-size: 13px;
  display: flex;
  align-items: center;
  gap: 6px;
  background: #0f3460;
  color: #e0e0e0;
}

.btn:hover {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(0,0,0,0.3);
}

.btn-primary {
  background: linear-gradient(135deg, #e94560, #ff7e5f);
  color: white;
}

.btn-success {
  background: linear-gradient(135deg, #11998e, #38ef7d);
  color: white;
}

.btn-default {
  background: #0f3460;
}

.btn-accent {
  background: linear-gradient(135deg, #f093fb, #f5576c);
  color: white;
}

.mode-switch {
  border: 1px solid rgba(240, 147, 251, 0.3);
}

.btn-icon {
  font-size: 14px;
}

.status-bar {
  display: flex;
  gap: 20px;
  align-items: center;
}

.status-item {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: #a0a0a0;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #555;
}

.status-dot.active {
  background: #38ef7d;
  box-shadow: 0 0 8px #38ef7d;
}

.status-label {
  font-size: 14px;
}

.app-main {
  flex: 1;
  display: flex;
  overflow: hidden;
}

.sidebar-left, .sidebar-right {
  width: 340px;
  background: #16213e;
  border: 1px solid #0f3460;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.sidebar-left {
  border-right: 1px solid #0f3460;
}

.sidebar-right {
  border-left: 1px solid #0f3460;
}

.center-panel {
  flex: 1;
  display: flex;
  flex-direction: column;
  background: #0d1b2a;
  overflow: hidden;
}

.viewer-header {
  height: 48px;
  background: #16213e;
  border-bottom: 1px solid #0f3460;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 16px;
  flex-shrink: 0;
}

.viewer-title {
  font-size: 14px;
  font-weight: 500;
  color: #e0e0e0;
}

.viewer-controls {
  display: flex;
  gap: 10px;
  align-items: center;
}

.mini-btn {
  padding: 5px 10px;
  border-radius: 4px;
  background: #0f3460;
  color: #e0e0e0;
  font-size: 12px;
  display: flex;
  align-items: center;
  gap: 4px;
}

.mini-btn:hover {
  background: #e94560;
}

.toggle {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 12px;
  color: #a0a0a0;
  cursor: pointer;
}

.toggle input {
  cursor: pointer;
}

.viewer-canvas {
  flex: 1;
  width: 100%;
}

.viewer-footer {
  height: 32px;
  background: #16213e;
  border-top: 1px solid #0f3460;
  display: flex;
  align-items: center;
  padding: 0 16px;
  gap: 24px;
  font-size: 12px;
  color: #a0a0a0;
  flex-shrink: 0;
}

.app-footer {
  height: 40px;
  background: #16213e;
  border-top: 2px solid #0f3460;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 20px;
  flex-shrink: 0;
  font-size: 12px;
  color: #a0a0a0;
}

.footer-left {
  display: flex;
  align-items: center;
  gap: 12px;
}

.progress-bar {
  width: 240px;
  height: 6px;
  background: #0f3460;
  border-radius: 3px;
  overflow: hidden;
  display: inline-block;
  vertical-align: middle;
}

.progress-fill {
  height: 100%;
  background: linear-gradient(90deg, #e94560, #38ef7d);
  transition: width 0.2s ease;
}
</style>
