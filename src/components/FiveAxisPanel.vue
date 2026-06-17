<template>
  <div class="fiveaxis-panel">
    <div class="panel-tabs">
      <div
        class="tab-item"
        :class="{ active: activeTab === 'config' }"
        @click="activeTab = 'config'"
      >
        ⚙ 机床参数
      </div>
      <div
        class="tab-item"
        :class="{ active: activeTab === 'convert' }"
        @click="activeTab = 'convert'"
      >
        🔄 后处理转换
      </div>
      <div
        class="tab-item"
        :class="{ active: activeTab === 'preview' }"
        @click="activeTab = 'preview'"
      >
        📋 转换预览
      </div>
    </div>

    <div class="tab-content">
      <div v-show="activeTab === 'config'" class="config-tab">
        <div class="panel-section">
          <div class="section-title">📐 A 轴旋转中心（绕 X 轴）</div>
          <div class="form-row-3">
            <div class="form-group small">
              <label>X (mm)</label>
              <input type="number" step="0.01" v-model.number="config.a_axis_center_x" />
            </div>
            <div class="form-group small">
              <label>Y (mm)</label>
              <input type="number" step="0.01" v-model.number="config.a_axis_center_y" />
            </div>
            <div class="form-group small">
              <label>Z (mm)</label>
              <input type="number" step="0.01" v-model.number="config.a_axis_center_z" />
            </div>
          </div>
        </div>

        <div class="panel-section">
          <div class="section-title">📐 C 轴旋转中心（绕 Z 轴）</div>
          <div class="form-row-3">
            <div class="form-group small">
              <label>X (mm)</label>
              <input type="number" step="0.01" v-model.number="config.c_axis_center_x" />
            </div>
            <div class="form-group small">
              <label>Y (mm)</label>
              <input type="number" step="0.01" v-model.number="config.c_axis_center_y" />
            </div>
            <div class="form-group small">
              <label>Z (mm)</label>
              <input type="number" step="0.01" v-model.number="config.c_axis_center_z" />
            </div>
          </div>
        </div>

        <div class="panel-section">
          <div class="section-title">🔀 旋转轴行程</div>
          <div class="form-row">
            <div class="form-group small">
              <label>A 轴最小 (°)</label>
              <input type="number" step="1" v-model.number="config.a_axis_min" />
            </div>
            <div class="form-group small">
              <label>A 轴最大 (°)</label>
              <input type="number" step="1" v-model.number="config.a_axis_max" />
            </div>
          </div>
          <div class="form-row">
            <div class="form-group small">
              <label>C 轴最小 (°)</label>
              <input type="number" step="1" v-model.number="config.c_axis_min" />
            </div>
            <div class="form-group small">
              <label>C 轴最大 (°)</label>
              <input type="number" step="1" v-model.number="config.c_axis_max" />
            </div>
          </div>
          <div class="form-row">
            <div class="form-group small">
              <label>A 轴回零点 (°)</label>
              <input type="number" step="1" v-model.number="config.a_axis_home" />
            </div>
            <div class="form-group small">
              <label>C 轴回零点 (°)</label>
              <input type="number" step="1" v-model.number="config.c_axis_home" />
            </div>
          </div>
        </div>

        <div class="panel-section">
          <div class="section-title">🔧 刀具与高级设置</div>
          <div class="form-group">
            <label>刀具长度补偿 (mm)</label>
            <input type="number" step="0.01" v-model.number="config.tool_length" />
          </div>
          <div class="form-row">
            <div class="form-group small">
              <label>A 轴方向</label>
              <select v-model.number="config.rotation_direction_a">
                <option :value="1">顺时针 (+)</option>
                <option :value="-1">逆时针 (-)</option>
              </select>
            </div>
            <div class="form-group small">
              <label>C 轴方向</label>
              <select v-model.number="config.rotation_direction_c">
                <option :value="1">顺时针 (+)</option>
                <option :value="-1">逆时针 (-)</option>
              </select>
            </div>
          </div>
          <div class="form-row">
            <div class="form-group small">
              <label>最大步距预警 (°)</label>
              <input type="number" step="0.5" v-model.number="config.max_angular_step" />
            </div>
            <div class="form-group small checkbox-group">
              <label>
                <input type="checkbox" v-model="config.enable_rtcp" />
                <span class="checkbox-label">启用 RTCP</span>
              </label>
            </div>
          </div>
        </div>

        <div class="button-row">
          <button class="btn btn-save" @click="saveConfig">
            💾 保存参数
          </button>
          <button class="btn btn-default" @click="resetConfig">
            ↺ 恢复默认
          </button>
        </div>
      </div>

      <div v-show="activeTab === 'convert'" class="convert-tab">
        <div class="status-banner" :class="hasGcode ? 'ok' : 'warn'">
          {{ hasGcode ? `✓ 已加载 ${totalLines} 行 G 代码` : '⚠ 请先加载三轴 G 代码文件' }}
        </div>

        <div class="panel-section">
          <div class="section-title">📊 机床结构预览</div>
          <div class="diagram-box">
            <div class="diagram-row">
              <div class="diagram-label">机床类型</div>
              <div class="diagram-value">5 轴 · A/C 双转台</div>
            </div>
            <div class="diagram-row">
              <div class="diagram-label">结构示意</div>
              <div class="diagram-schematic">
                <pre>
       [ 主轴 Z ↑ ]
          | 刀具
          v  (刀位点 XYZ)
    ┌─────────────┐
    │   工件台    │ ← C轴 绕Z旋转
    │     (C)     │
    │   =======   │ ← A轴 绕X旋转
    │   底座(A)   │
    └──────┬──────┘
         床身</pre>
              </div>
            </div>
          </div>
        </div>

        <div class="panel-section">
          <div class="section-title">🛠 后处理设置</div>
          <div class="form-group">
            <label>
              <input type="checkbox" v-model="exportSettings.includeHeader" />
              <span class="checkbox-label">包含标准 G 代码头/尾（含回零）</span>
            </label>
          </div>
          <div class="form-group">
            <label>
              <input type="checkbox" v-model="exportSettings.includeRTCP" :disabled="!config.enable_rtcp" />
              <span class="checkbox-label">启用 RTCP (G43.4) 指令</span>
            </label>
          </div>
          <div class="form-group">
            <label>
              <input type="checkbox" v-model="exportSettings.optimizeAngles" />
              <span class="checkbox-label">C 轴角度最短路径优化</span>
            </label>
          </div>
        </div>

        <div class="button-row">
          <button
            class="btn btn-primary"
            :disabled="converting || !hasGcode"
            @click="runConvert"
          >
            <span v-if="converting">⏳</span>
            <span v-else>🔄</span>
            {{ converting ? '正在转换...' : '执行三轴转五轴' }}
          </button>
          <button
            class="btn btn-success"
            :disabled="!convertResult"
            @click="exportFile"
          >
            💾 导出五轴 G 代码
          </button>
          <button
            v-if="convertResult"
            class="btn btn-accent"
            :disabled="!isPortOpen"
            @click="sendFiveAxis"
          >
            ⚡ 直接下发加工
          </button>
        </div>

        <div v-if="convertResult" class="convert-summary">
          <div class="section-title">✅ 转换结果</div>
          <div class="summary-grid">
            <div class="summary-item">
              <div class="sum-label">总点数</div>
              <div class="sum-value">{{ convertResult.inverse_result.total_points }}</div>
            </div>
            <div class="summary-item">
              <div class="sum-label">超范围</div>
              <div class="sum-value" :class="{ danger: convertResult.inverse_result.out_of_range_count > 0 }">
                {{ convertResult.inverse_result.out_of_range_count }}
              </div>
            </div>
            <div class="summary-item">
              <div class="sum-label">A 轴范围</div>
              <div class="sum-value small">{{ convertResult.inverse_result.min_a }}° ~ {{ convertResult.inverse_result.max_a }}°</div>
            </div>
            <div class="summary-item">
              <div class="sum-label">C 轴范围</div>
              <div class="sum-value small">{{ convertResult.inverse_result.min_c }}° ~ {{ convertResult.inverse_result.max_c }}°</div>
            </div>
          </div>
          <div v-if="convertResult.inverse_result.warnings && convertResult.inverse_result.warnings.length > 0" class="warning-list">
            <div class="warn-title">⚠ 警告信息 ({{ Math.min(convertResult.inverse_result.warnings.length, 20) }}条)</div>
            <div class="warn-item" v-for="(w, i) in convertResult.inverse_result.warnings.slice(0, 20)" :key="i">
              {{ w }}
            </div>
          </div>
        </div>
      </div>

      <div v-show="activeTab === 'preview'" class="preview-tab">
        <div class="preview-header">
          <div class="preview-stats">
            预览行数: {{ convertResult ? convertResult.preview_lines.length : 0 }}
          </div>
          <input
            type="text"
            class="search-input"
            v-model="previewFilter"
            placeholder="🔍 过滤代码行..."
          />
        </div>

        <div class="preview-table-wrapper">
          <table class="preview-table" v-if="convertResult">
            <thead>
              <tr>
                <th class="col-no">#</th>
                <th class="col-orig">原三轴代码</th>
                <th class="col-arrow"></th>
                <th class="col-conv">五轴代码</th>
                <th class="col-ax">A(°)</th>
                <th class="col-ax">C(°)</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="(line, idx) in filteredPreview"
                :key="line.line_index"
                :class="{ 'has-move': line.has_move, 'comment': line.is_comment, 'highlight': highlightLine === idx }"
                @mouseenter="highlightLine = idx"
                @mouseleave="highlightLine = -1"
              >
                <td class="col-no">{{ line.line_index + 1 }}</td>
                <td class="col-orig mono">{{ line.original }}</td>
                <td class="col-arrow">→</td>
                <td class="col-conv mono fiveaxis">{{ line.converted }}</td>
                <td class="col-ax mono" v-if="line.has_move || line.a !== 0">
                  {{ line.a.toFixed(2) }}
                </td>
                <td class="col-ax mono" v-else>-</td>
                <td class="col-ax mono" v-if="line.has_move || line.c !== 0">
                  {{ line.c.toFixed(2) }}
                </td>
                <td class="col-ax mono" v-else>-</td>
              </tr>
              <tr v-if="filteredPreview.length === 0">
                <td colspan="6" class="empty-row">没有匹配的代码行</td>
              </tr>
            </tbody>
          </table>
          <div v-else class="empty-state">
            <div class="empty-icon">📋</div>
            <div class="empty-text">请先执行三轴转五轴转换</div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { ref, reactive, computed, watch, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/tauri'
import { save } from '@tauri-apps/api/dialog'

const props = defineProps({
  gcodeLines: { type: Array, default: () => [] },
  isPortOpen: { type: Boolean, default: false },
})

const emit = defineEmits(['send-fiveaxis', 'config-updated'])

const activeTab = ref('config')
const converting = ref(false)
const previewFilter = ref('')
const highlightLine = ref(-1)
const convertResult = ref(null)

const config = reactive({
  a_axis_center_x: 0,
  a_axis_center_y: 0,
  a_axis_center_z: 0,
  c_axis_center_x: 0,
  c_axis_center_y: 0,
  c_axis_center_z: 0,
  a_axis_min: -120,
  a_axis_max: 30,
  c_axis_min: -360,
  c_axis_max: 360,
  a_axis_home: 0,
  c_axis_home: 0,
  tool_length: 0,
  rotation_direction_a: 1,
  rotation_direction_c: 1,
  max_angular_step: 5,
  enable_rtcp: true,
})

const exportSettings = reactive({
  includeHeader: true,
  includeRTCP: true,
  optimizeAngles: true,
})

const hasGcode = computed(() => props.gcodeLines.length > 0)
const totalLines = computed(() => props.gcodeLines.length)

const filteredPreview = computed(() => {
  if (!convertResult.value) return []
  const list = convertResult.value.preview_lines
  const f = previewFilter.value.trim().toLowerCase()
  if (!f) return list
  return list.filter(l =>
    l.original.toLowerCase().includes(f) ||
    l.converted.toLowerCase().includes(f)
  )
})

async function loadConfig() {
  try {
    const cfg = await invoke('get_machine_config')
    Object.assign(config, cfg)
  } catch (e) {
    console.warn('加载机床参数失败，使用默认值:', e)
  }
}

async function saveConfig() {
  try {
    await invoke('set_machine_config', { config: { ...config } })
    emit('config-updated', { ...config })
    if (convertResult.value) {
      convertResult.value = null
    }
    flashMessage('机床参数已保存 ✓')
  } catch (e) {
    alert('保存失败: ' + e)
  }
}

function resetConfig() {
  Object.assign(config, {
    a_axis_center_x: 0, a_axis_center_y: 0, a_axis_center_z: 0,
    c_axis_center_x: 0, c_axis_center_y: 0, c_axis_center_z: 0,
    a_axis_min: -120, a_axis_max: 30,
    c_axis_min: -360, c_axis_max: 360,
    a_axis_home: 0, c_axis_home: 0,
    tool_length: 0,
    rotation_direction_a: 1, rotation_direction_c: 1,
    max_angular_step: 5,
    enable_rtcp: true,
  })
}

async function runConvert() {
  if (!hasGcode.value) return
  converting.value = true
  try {
    convertResult.value = await invoke('convert_3axis_to_5axis', {
      lines: props.gcodeLines,
    })
    activeTab.value = 'preview'
  } catch (e) {
    alert('转换失败: ' + e)
  } finally {
    converting.value = false
  }
}

async function exportFile() {
  if (!convertResult.value) return
  try {
    const path = await save({
      title: '导出五轴 G 代码',
      defaultPath: 'output_5axis.nc',
      filters: [
        { name: 'G-Code', extensions: ['nc', 'gcode', 'ngc', 'tap', 'cnc'] },
        { name: '所有文件', extensions: ['*'] },
      ],
    })
    if (!path) return
    const result = await invoke('export_five_axis_gcode', {
      lines: props.gcodeLines,
      outputPath: path,
      headerComments: [
        'Generated by CNC Toolpath Controller',
        '5-Axis Post Processor - A/C Double Rotary Table',
      ],
    })
    flashMessage(`已导出至: ${result}`)
  } catch (e) {
    alert('导出失败: ' + e)
  }
}

async function sendFiveAxis() {
  if (!convertResult.value) return
  emit('send-fiveaxis', convertResult.value.five_axis_lines)
}

function flashMessage(msg) {
  const el = document.createElement('div')
  el.textContent = msg
  el.style.cssText = `
    position: fixed; top: 20px; right: 20px;
    background: #11998e; color: white;
    padding: 12px 24px; border-radius: 6px;
    box-shadow: 0 4px 16px rgba(0,0,0,0.3);
    z-index: 99999; font-size: 14px;
    animation: slidein 0.3s ease;
  `
  document.body.appendChild(el)
  setTimeout(() => {
    el.style.opacity = '0'
    el.style.transition = 'opacity 0.3s'
    setTimeout(() => el.remove(), 300)
  }, 2000)
}

onMounted(() => {
  loadConfig()
})

watch(() => props.gcodeLines, () => {
  convertResult.value = null
})
</script>

<style scoped>
.fiveaxis-panel {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  background: #16213e;
  overflow: hidden;
}

.panel-tabs {
  display: flex;
  background: #0f1626;
  border-bottom: 2px solid #0f3460;
  flex-shrink: 0;
}

.tab-item {
  flex: 1;
  padding: 12px 8px;
  text-align: center;
  font-size: 12px;
  color: #8899aa;
  cursor: pointer;
  border-bottom: 2px solid transparent;
  margin-bottom: -2px;
  transition: all 0.2s;
}

.tab-item:hover {
  color: #e0e0e0;
  background: rgba(233, 69, 96, 0.05);
}

.tab-item.active {
  color: #e94560;
  border-bottom-color: #e94560;
  background: rgba(233, 69, 96, 0.08);
  font-weight: 600;
}

.tab-content {
  flex: 1;
  overflow-y: auto;
  padding: 16px;
}

.panel-section {
  margin-bottom: 20px;
}

.section-title {
  font-size: 12px;
  font-weight: 600;
  color: #e94560;
  margin-bottom: 10px;
  padding-bottom: 6px;
  border-bottom: 1px solid rgba(233, 69, 96, 0.2);
  letter-spacing: 0.3px;
}

.form-row, .form-row-3 {
  display: flex;
  gap: 10px;
  margin-bottom: 10px;
}

.form-row-3 > .form-group { flex: 1; }

.form-group {
  margin-bottom: 10px;
}

.form-group.small {
  flex: 1;
}

.form-group label {
  display: block;
  font-size: 10px;
  color: #8899aa;
  margin-bottom: 4px;
  text-transform: uppercase;
  letter-spacing: 0.4px;
}

.form-group input[type='number'],
.form-group select {
  width: 100%;
  padding: 7px 10px;
  background: #0f1626;
  border: 1px solid #0f3460;
  border-radius: 5px;
  color: #e0e0e0;
  font-size: 12px;
  font-family: monospace;
  transition: border-color 0.2s;
}

.form-group input:focus,
.form-group select:focus {
  outline: none;
  border-color: #e94560;
}

.checkbox-group label {
  display: flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
  text-transform: none;
  letter-spacing: 0;
  font-size: 12px;
  color: #e0e0e0;
  margin-top: 16px;
}

.checkbox-group input[type='checkbox'] {
  width: 16px;
  height: 16px;
  accent-color: #e94560;
}

.checkbox-label {
  margin-left: 2px;
}

.button-row {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 16px;
}

.btn {
  width: 100%;
  padding: 10px 14px;
  border-radius: 6px;
  font-size: 13px;
  font-weight: 500;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  transition: all 0.2s;
  cursor: pointer;
  border: none;
}

.btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  transform: none !important;
  box-shadow: none !important;
}

.btn-save {
  background: linear-gradient(135deg, #e94560, #ff7e5f);
  color: white;
}
.btn-save:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(233, 69, 96, 0.3);
}

.btn-default {
  background: #0f3460;
  color: #a0a0a0;
}
.btn-default:hover:not(:disabled) {
  background: #1a4a80;
  color: #e0e0e0;
}

.btn-primary {
  background: linear-gradient(135deg, #667eea, #764ba2);
  color: white;
}
.btn-primary:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(102, 126, 234, 0.4);
}

.btn-success {
  background: linear-gradient(135deg, #11998e, #38ef7d);
  color: white;
}
.btn-success:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(56, 239, 125, 0.3);
}

.btn-accent {
  background: linear-gradient(135deg, #f093fb, #f5576c);
  color: white;
}
.btn-accent:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(245, 87, 108, 0.4);
}

.status-banner {
  padding: 12px 14px;
  border-radius: 6px;
  font-size: 12px;
  margin-bottom: 16px;
  font-weight: 500;
}

.status-banner.ok {
  background: rgba(56, 239, 125, 0.1);
  border: 1px solid rgba(56, 239, 125, 0.3);
  color: #38ef7d;
}

.status-banner.warn {
  background: rgba(243, 156, 18, 0.1);
  border: 1px solid rgba(243, 156, 18, 0.3);
  color: #f39c12;
}

.diagram-box {
  background: #0f1626;
  border: 1px solid rgba(15, 52, 96, 0.6);
  border-radius: 6px;
  padding: 14px;
}

.diagram-row {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  margin-bottom: 10px;
  gap: 12px;
}

.diagram-row:last-child { margin-bottom: 0; }

.diagram-label {
  font-size: 11px;
  color: #8899aa;
  white-space: nowrap;
}

.diagram-value {
  font-size: 12px;
  font-weight: 600;
  color: #8be9fd;
  font-family: monospace;
}

.diagram-schematic {
  flex: 1;
  background: #0a1018;
  padding: 10px;
  border-radius: 4px;
  border: 1px solid rgba(233, 69, 96, 0.15);
}

.diagram-schematic pre {
  margin: 0;
  font-size: 10px;
  line-height: 1.5;
  color: #a0a0a0;
  font-family: 'Consolas', monospace;
}

.convert-summary {
  margin-top: 18px;
  padding: 14px;
  background: rgba(56, 239, 125, 0.06);
  border: 1px solid rgba(56, 239, 125, 0.25);
  border-radius: 8px;
}

.summary-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  margin-bottom: 12px;
}

.summary-item {
  background: #0f1626;
  padding: 8px 10px;
  border-radius: 5px;
}

.sum-label {
  font-size: 10px;
  color: #8899aa;
  text-transform: uppercase;
  letter-spacing: 0.4px;
}

.sum-value {
  font-size: 16px;
  font-weight: 700;
  color: #38ef7d;
  font-family: monospace;
  margin-top: 2px;
}

.sum-value.small {
  font-size: 11px;
}

.sum-value.danger {
  color: #e94560;
}

.warning-list {
  margin-top: 10px;
}

.warn-title {
  font-size: 11px;
  color: #f39c12;
  font-weight: 600;
  margin-bottom: 6px;
}

.warn-item {
  font-size: 11px;
  color: #ffa056;
  padding: 3px 0;
  border-bottom: 1px dashed rgba(243, 156, 18, 0.15);
  font-family: monospace;
}

.preview-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  margin-bottom: 12px;
}

.preview-stats {
  font-size: 11px;
  color: #8899aa;
}

.search-input {
  flex: 1;
  max-width: 200px;
  padding: 6px 10px;
  background: #0f1626;
  border: 1px solid #0f3460;
  border-radius: 4px;
  color: #e0e0e0;
  font-size: 11px;
}

.preview-table-wrapper {
  max-height: calc(100vh - 200px);
  overflow: auto;
  border: 1px solid #0f3460;
  border-radius: 6px;
}

.preview-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11px;
}

.preview-table thead {
  position: sticky;
  top: 0;
  z-index: 2;
}

.preview-table th {
  background: #0f1626;
  padding: 8px 6px;
  text-align: left;
  color: #e94560;
  font-weight: 600;
  font-size: 10px;
  text-transform: uppercase;
  letter-spacing: 0.3px;
  border-bottom: 2px solid #0f3460;
}

.preview-table td {
  padding: 5px 6px;
  border-bottom: 1px solid rgba(15, 52, 96, 0.4);
  vertical-align: middle;
  white-space: nowrap;
}

.preview-table tbody tr {
  transition: background 0.15s;
}

.preview-table tbody tr.highlight {
  background: rgba(233, 69, 96, 0.08);
}

.preview-table tbody tr.has-move {
  background: rgba(56, 239, 125, 0.03);
}

.preview-table tbody tr.comment {
  color: #666;
  font-style: italic;
}

.col-no {
  width: 44px;
  color: #8899aa;
  text-align: right;
  font-family: monospace;
}

.col-orig {
  color: #a0c4ff;
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.col-arrow {
  width: 22px;
  color: #e94560;
  text-align: center;
  font-weight: bold;
}

.col-conv {
  color: #38ef7d;
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.col-conv.fiveaxis {
  color: #8be9fd;
  font-weight: 500;
}

.col-ax {
  width: 62px;
  text-align: right;
  color: #f5a3ff;
  font-weight: 600;
}

.mono {
  font-family: 'Consolas', 'Courier New', monospace;
}

.empty-state, .empty-row {
  text-align: center;
  padding: 40px 20px;
  color: #556;
}

.empty-icon {
  font-size: 40px;
  margin-bottom: 12px;
  opacity: 0.6;
}

.empty-text {
  font-size: 13px;
}
</style>
