<template>
  <div class="serial-panel">
    <div class="panel-section">
      <div class="section-title">🔌 串口连接</div>

      <div class="form-group">
        <label>串口号</label>
        <select v-model="config.port_name" @change="$emit('update:config', 'port_name', config.port_name)">
          <option v-for="p in ports" :key="p.name" :value="p.name">
            {{ p.name }}
            <template v-if="p.description">({{ p.description }})</template>
            <template v-if="p.port_type">[{{ p.port_type }}]</template>
          </option>
          <option v-if="ports.length === 0" value="">未检测到串口</option>
        </select>
      </div>

      <div class="form-row">
        <div class="form-group small">
          <label>波特率</label>
          <select v-model.number="config.baud_rate" @change="$emit('update:config', 'baud_rate', config.baud_rate)">
            <option :value="9600">9600</option>
            <option :value="19200">19200</option>
            <option :value="38400">38400</option>
            <option :value="57600">57600</option>
            <option :value="115200">115200</option>
            <option :value="230400">230400</option>
            <option :value="256000">256000</option>
          </select>
        </div>
        <div class="form-group small">
          <label>数据位</label>
          <select v-model.number="config.data_bits" @change="$emit('update:config', 'data_bits', config.data_bits)">
            <option :value="5">5</option>
            <option :value="6">6</option>
            <option :value="7">7</option>
            <option :value="8">8</option>
          </select>
        </div>
      </div>

      <div class="form-row">
        <div class="form-group small">
          <label>停止位</label>
          <select v-model.number="config.stop_bits" @change="$emit('update:config', 'stop_bits', config.stop_bits)">
            <option :value="1">1</option>
            <option :value="2">2</option>
          </select>
        </div>
        <div class="form-group small">
          <label>校验位</label>
          <select v-model="config.parity" @change="$emit('update:config', 'parity', config.parity)">
            <option value="None">None</option>
            <option value="Odd">Odd</option>
            <option value="Even">Even</option>
          </select>
        </div>
      </div>

      <div class="button-row">
        <button
          v-if="!isOpen"
          class="btn btn-open"
          @click="$emit('open-port')"
          :disabled="!config.port_name"
        >
          <span>🔗</span> 连接
        </button>
        <button
          v-else
          class="btn btn-close"
          @click="$emit('close-port')"
        >
          <span>⛔</span> 断开
        </button>
      </div>
    </div>

    <div class="panel-section">
      <div class="section-title">⚡ 加工控制</div>

      <div class="form-group">
        <label>背压流控模式</label>
        <div class="mode-indicator">
          <span class="mode-badge active">OK 应答</span>
          <span class="mode-desc">等待下位机 OK 后再发下一条</span>
        </div>
      </div>

      <div class="form-group">
        <label>超时时间 (ms)</label>
        <div class="slider-group">
          <input
            type="range"
            min="500"
            max="10000"
            step="500"
            :value="timeout"
            @input="$emit('update:timeout', Number($event.target.value))"
          />
          <span class="slider-value">{{ timeout }}ms</span>
        </div>
      </div>

      <div class="control-grid">
        <button
          class="ctrl-btn ctrl-start"
          @click="$emit('start-send')"
          :disabled="isSending || !isOpen"
        >
          <span class="ctrl-icon">▶</span>
          <span class="ctrl-label">开始</span>
        </button>
        <button
          v-if="!isPaused"
          class="ctrl-btn ctrl-pause"
          @click="$emit('pause-send')"
          :disabled="!isSending"
        >
          <span class="ctrl-icon">⏸</span>
          <span class="ctrl-label">暂停</span>
        </button>
        <button
          v-else
          class="ctrl-btn ctrl-resume"
          @click="$emit('resume-send')"
          :disabled="!isSending"
        >
          <span class="ctrl-icon">⏵</span>
          <span class="ctrl-label">继续</span>
        </button>
        <button
          class="ctrl-btn ctrl-stop"
          @click="$emit('stop-send')"
          :disabled="!isSending"
        >
          <span class="ctrl-icon">⏹</span>
          <span class="ctrl-label">停止</span>
        </button>
      </div>
    </div>

    <div class="panel-section">
      <div class="section-title">📡 流控状态</div>

      <div class="flow-status-grid">
        <div class="flow-cell">
          <div class="flow-label">连接状态</div>
          <div class="flow-value" :class="{ ok: isOpen, err: !isOpen }">
            {{ isOpen ? '已连接' : '未连接' }}
          </div>
        </div>
        <div class="flow-cell">
          <div class="flow-label">流控状态</div>
          <div class="flow-value" :class="flowStateClass">
            {{ flowStateText }}
          </div>
        </div>
        <div class="flow-cell">
          <div class="flow-label">在飞指令</div>
          <div class="flow-value num">{{ status.in_flight }} / {{ status.window_size }}</div>
        </div>
        <div class="flow-cell">
          <div class="flow-label">队列剩余</div>
          <div class="flow-value num">{{ status.queue_size }}</div>
        </div>
      </div>

      <div class="queue-bar-container">
        <div class="queue-bar">
          <div
            class="queue-fill"
            :style="{ width: queueFillPercent + '%' }"
            :class="queueFillClass"
          ></div>
        </div>
        <div class="queue-labels">
          <span>队列水位</span>
          <span>{{ queueFillPercent.toFixed(0) }}%</span>
        </div>
      </div>

      <div class="stats-row">
        <div class="stat-item">
          <span class="stat-label">OK</span>
          <span class="stat-value ok">{{ status.ok_count }}</span>
        </div>
        <div class="stat-item">
          <span class="stat-label">ERR</span>
          <span class="stat-value err">{{ status.error_count }}</span>
        </div>
        <div class="stat-item">
          <span class="stat-label">重试</span>
          <span class="stat-value retry">{{ status.retry_count }}</span>
        </div>
      </div>

      <div class="ack-box" v-if="status.last_ack">
        <div class="ack-label">最近应答</div>
        <div class="ack-content ok">{{ status.last_ack }}</div>
      </div>

      <div class="ack-box error" v-if="status.last_error">
        <div class="ack-label">最近错误</div>
        <div class="ack-content err">{{ status.last_error }}</div>
      </div>
    </div>

    <div class="panel-section tips-section">
      <div class="section-title">💡 背压机制说明</div>
      <ul class="tips-list">
        <li>每条指令发送后等待下位机返回 <code>OK</code></li>
        <li>收到 OK 后自动填充窗口并发送下一条</li>
        <li>超时未收到应答自动重试（最多3次）</li>
        <li>队列水位过高时前端可直观观察到</li>
        <li>UI 线程与硬件线程完全解耦，永不假死</li>
      </ul>
    </div>
  </div>
</template>

<script setup>
import { computed } from 'vue'

const props = defineProps({
  ports: { type: Array, default: () => [] },
  config: {
    type: Object,
    default: () => ({
      port_name: '',
      baud_rate: 115200,
      data_bits: 8,
      stop_bits: 1,
      parity: 'None',
    }),
  },
  isOpen: { type: Boolean, default: false },
  isSending: { type: Boolean, default: false },
  isPaused: { type: Boolean, default: false },
  delay: { type: Number, default: 50 },
  timeout: { type: Number, default: 5000 },
  status: {
    type: Object,
    default: () => ({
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
    }),
  },
})

defineEmits([
  'update:config',
  'open-port',
  'close-port',
  'start-send',
  'pause-send',
  'resume-send',
  'stop-send',
  'update:delay',
  'update:timeout',
])

const parityShort = computed(() => {
  const p = props.config.parity
  if (p === 'None') return 'N'
  if (p === 'Odd') return 'O'
  if (p === 'Even') return 'E'
  return 'N'
})

const flowStateText = computed(() => {
  const s = props.status.flow_state
  if (s === 'sending') return '发送中'
  if (s === 'paused') return '已暂停'
  if (s === 'idle') return '空闲'
  return '未知'
})

const flowStateClass = computed(() => {
  const s = props.status.flow_state
  if (s === 'sending') return 'sending'
  if (s === 'paused') return 'paused'
  return 'idle'
})

const queueFillPercent = computed(() => {
  const cap = props.status.queue_capacity || 500
  const size = props.status.queue_size || 0
  return Math.min(100, (size / cap) * 100)
})

const queueFillClass = computed(() => {
  const pct = queueFillPercent.value
  if (pct > 80) return 'danger'
  if (pct > 50) return 'warning'
  return 'normal'
})
</script>

<style scoped>
.serial-panel {
  width: 100%;
  height: 100%;
  overflow-y: auto;
  padding: 0;
  background: #16213e;
}

.panel-section {
  padding: 16px 16px;
  border-bottom: 1px solid #0f3460;
}

.section-title {
  font-size: 13px;
  font-weight: 600;
  color: #e94560;
  margin-bottom: 14px;
  padding-bottom: 8px;
  border-bottom: 1px solid rgba(233, 69, 96, 0.2);
}

.form-group {
  margin-bottom: 12px;
}

.form-group.small {
  flex: 1;
}

.form-group label {
  display: block;
  font-size: 11px;
  color: #8899aa;
  margin-bottom: 5px;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.form-row {
  display: flex;
  gap: 10px;
}

select {
  width: 100%;
  padding: 8px 10px;
  background: #0f1626;
  border: 1px solid #0f3460;
  border-radius: 6px;
  color: #e0e0e0;
  font-size: 13px;
  transition: all 0.2s;
}

select:focus {
  border-color: #e94560;
  box-shadow: 0 0 0 2px rgba(233, 69, 96, 0.2);
}

select:disabled {
  opacity: 0.5;
}

.button-row {
  margin-top: 14px;
}

.btn {
  width: 100%;
  padding: 10px 16px;
  border-radius: 6px;
  font-size: 14px;
  font-weight: 500;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  transition: all 0.2s;
}

.btn-open {
  background: linear-gradient(135deg, #11998e, #38ef7d);
  color: white;
}

.btn-open:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 16px rgba(56, 239, 125, 0.3);
}

.btn-close {
  background: linear-gradient(135deg, #e94560, #c0392b);
  color: white;
}

.btn-close:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 16px rgba(233, 69, 96, 0.3);
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
  transform: none;
  box-shadow: none;
}

.mode-indicator {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.mode-badge {
  display: inline-block;
  padding: 4px 10px;
  background: linear-gradient(135deg, #11998e, #38ef7d);
  color: white;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 600;
  width: fit-content;
}

.mode-desc {
  font-size: 11px;
  color: #8899aa;
}

.slider-group {
  display: flex;
  align-items: center;
  gap: 12px;
}

.slider-group input[type='range'] {
  flex: 1;
  height: 4px;
  appearance: none;
  background: #0f3460;
  border-radius: 2px;
  outline: none;
}

.slider-group input[type='range']::-webkit-slider-thumb {
  appearance: none;
  width: 16px;
  height: 16px;
  background: #e94560;
  border-radius: 50%;
  cursor: pointer;
  box-shadow: 0 0 6px rgba(233, 69, 96, 0.5);
}

.slider-value {
  min-width: 56px;
  text-align: right;
  font-family: monospace;
  font-size: 13px;
  color: #e0e0e0;
  font-weight: 500;
}

.control-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}

.ctrl-btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 12px 8px;
  border-radius: 8px;
  background: #0f3460;
  color: #e0e0e0;
  transition: all 0.2s;
  gap: 4px;
}

.ctrl-btn:hover:not(:disabled) {
  transform: translateY(-1px);
}

.ctrl-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

.ctrl-icon {
  font-size: 20px;
}

.ctrl-label {
  font-size: 11px;
  font-weight: 500;
}

.ctrl-start {
  background: linear-gradient(135deg, #11998e, #38ef7d);
  color: white;
}
.ctrl-start:hover:not(:disabled) {
  box-shadow: 0 4px 12px rgba(56, 239, 125, 0.3);
}

.ctrl-pause {
  background: linear-gradient(135deg, #f39c12, #e67e22);
  color: white;
}
.ctrl-pause:hover:not(:disabled) {
  box-shadow: 0 4px 12px rgba(243, 156, 18, 0.3);
}

.ctrl-resume {
  background: linear-gradient(135deg, #3498db, #2980b9);
  color: white;
}
.ctrl-resume:hover:not(:disabled) {
  box-shadow: 0 4px 12px rgba(52, 152, 219, 0.3);
}

.ctrl-stop {
  background: linear-gradient(135deg, #e94560, #c0392b);
  color: white;
}
.ctrl-stop:hover:not(:disabled) {
  box-shadow: 0 4px 12px rgba(233, 69, 96, 0.3);
}

.flow-status-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  margin-bottom: 14px;
}

.flow-cell {
  background: #0f1626;
  border: 1px solid rgba(15, 52, 96, 0.6);
  border-radius: 6px;
  padding: 8px 10px;
}

.flow-label {
  font-size: 10px;
  color: #8899aa;
  text-transform: uppercase;
  letter-spacing: 0.5px;
  margin-bottom: 3px;
}

.flow-value {
  font-size: 13px;
  font-weight: 600;
  color: #e0e0e0;
}

.flow-value.ok { color: #38ef7d; }
.flow-value.err { color: #e94560; }
.flow-value.num { font-family: monospace; color: #8be9fd; }
.flow-value.sending { color: #38ef7d; animation: pulse-green 1s ease-in-out infinite; }
.flow-value.paused { color: #f39c12; }
.flow-value.idle { color: #8899aa; }

@keyframes pulse-green {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.6; }
}

.queue-bar-container {
  margin-bottom: 12px;
}

.queue-bar {
  height: 10px;
  background: #0f1626;
  border-radius: 5px;
  overflow: hidden;
  border: 1px solid rgba(15, 52, 96, 0.6);
}

.queue-fill {
  height: 100%;
  transition: width 0.3s ease;
  border-radius: 5px;
}

.queue-fill.normal { background: linear-gradient(90deg, #11998e, #38ef7d); }
.queue-fill.warning { background: linear-gradient(90deg, #f39c12, #e67e22); }
.queue-fill.danger { background: linear-gradient(90deg, #e94560, #c0392b); }

.queue-labels {
  display: flex;
  justify-content: space-between;
  font-size: 10px;
  color: #8899aa;
  margin-top: 4px;
  text-transform: uppercase;
  letter-spacing: 0.3px;
}

.stats-row {
  display: flex;
  gap: 8px;
  margin-bottom: 12px;
}

.stat-item {
  flex: 1;
  background: #0f1626;
  border: 1px solid rgba(15, 52, 96, 0.6);
  border-radius: 6px;
  padding: 6px 8px;
  text-align: center;
}

.stat-label {
  display: block;
  font-size: 10px;
  color: #8899aa;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.stat-value {
  display: block;
  font-size: 14px;
  font-weight: 700;
  font-family: monospace;
  margin-top: 2px;
}

.stat-value.ok { color: #38ef7d; }
.stat-value.err { color: #e94560; }
.stat-value.retry { color: #f39c12; }

.ack-box {
  background: rgba(56, 239, 125, 0.1);
  border: 1px solid rgba(56, 239, 125, 0.3);
  border-radius: 6px;
  padding: 8px 10px;
  margin-bottom: 8px;
}

.ack-box.error {
  background: rgba(233, 69, 96, 0.1);
  border-color: rgba(233, 69, 96, 0.3);
}

.ack-label {
  font-size: 10px;
  color: #8899aa;
  text-transform: uppercase;
  letter-spacing: 0.5px;
  margin-bottom: 3px;
}

.ack-content {
  font-size: 12px;
  font-family: monospace;
  word-break: break-all;
}

.ack-content.ok { color: #38ef7d; }
.ack-content.err { color: #e94560; }

.tips-section {
  background: #0a1018;
  border-bottom: none;
}

.tips-list {
  list-style: none;
  padding: 0;
}

.tips-list li {
  padding: 6px 0 6px 20px;
  font-size: 12px;
  color: #8899aa;
  position: relative;
  line-height: 1.5;
}

.tips-list li::before {
  content: '•';
  position: absolute;
  left: 6px;
  color: #e94560;
  font-weight: bold;
}

.tips-list code {
  background: #0f1626;
  padding: 1px 5px;
  border-radius: 3px;
  color: #8be9fd;
  font-family: monospace;
  font-size: 11px;
}
</style>
