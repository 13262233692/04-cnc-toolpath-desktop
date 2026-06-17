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
        <label>发送间隔 (ms)</label>
        <div class="slider-group">
          <input
            type="range"
            min="0"
            max="500"
            step="5"
            :value="delay"
            @input="$emit('update:delay', Number($event.target.value))"
          />
          <span class="slider-value">{{ delay }}ms</span>
        </div>
        <div class="delay-presets">
          <button class="preset-btn" @click="$emit('update:delay', 0)">即时</button>
          <button class="preset-btn" @click="$emit('update:delay', 20)">快</button>
          <button class="preset-btn" @click="$emit('update:delay', 50)">中</button>
          <button class="preset-btn" @click="$emit('update:delay', 100)">慢</button>
          <button class="preset-btn" @click="$emit('update:delay', 300)">很慢</button>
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
      <div class="section-title">📡 连接状态</div>
      <div class="status-grid">
        <div class="status-cell">
          <div class="status-indicator" :class="{ connected: isOpen }"></div>
          <div class="status-text">
            <span class="status-label">物理连接</span>
            <span class="status-value">{{ isOpen ? '已连接' : '未连接' }}</span>
          </div>
        </div>
        <div class="status-cell">
          <div class="status-indicator" :class="{ connected: isSending, sending: isSending && !isPaused }"></div>
          <div class="status-text">
            <span class="status-label">传输状态</span>
            <span class="status-value">
              {{ isSending ? (isPaused ? '已暂停' : '传输中') : '空闲' }}
            </span>
          </div>
        </div>
      </div>

      <div class="info-box" v-if="isOpen">
        <div class="info-row">
          <span>端口:</span>
          <span class="info-value">{{ config.port_name }}</span>
        </div>
        <div class="info-row">
          <span>波特率:</span>
          <span class="info-value">{{ config.baud_rate }}</span>
        </div>
        <div class="info-row">
          <span>格式:</span>
          <span class="info-value">{{ config.data_bits }}{{ parityShort }}-{{ config.stop_bits }}</span>
        </div>
      </div>
    </div>

    <div class="panel-section tips-section">
      <div class="section-title">💡 使用提示</div>
      <ul class="tips-list">
        <li>先加载 G 代码文件，再连接串口</li>
        <li>确保下位机控制器已上电并就绪</li>
        <li>点击代码行可跳转到对应位置</li>
        <li>Canvas 支持鼠标滚轮缩放与拖拽平移</li>
        <li>建议先降低速率测试连接稳定性</li>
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
])

const parityShort = computed(() => {
  const p = props.config.parity
  if (p === 'None') return 'N'
  if (p === 'Odd') return 'O'
  if (p === 'Even') return 'E'
  return 'N'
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
  min-width: 48px;
  text-align: right;
  font-family: monospace;
  font-size: 13px;
  color: #e0e0e0;
  font-weight: 500;
}

.delay-presets {
  display: flex;
  gap: 6px;
  margin-top: 8px;
}

.preset-btn {
  flex: 1;
  padding: 5px 0;
  background: #0f3460;
  border: 1px solid rgba(15, 52, 96, 0.8);
  color: #a0a0a0;
  border-radius: 4px;
  font-size: 11px;
  transition: all 0.15s;
}

.preset-btn:hover {
  background: #e94560;
  color: white;
  border-color: #e94560;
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

.status-grid {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.status-cell {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  background: #0f1626;
  border-radius: 8px;
  border: 1px solid rgba(15, 52, 96, 0.5);
}

.status-indicator {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #555;
  flex-shrink: 0;
  box-shadow: 0 0 0 2px rgba(85, 85, 85, 0.2);
}

.status-indicator.connected {
  background: #38ef7d;
  box-shadow: 0 0 0 2px rgba(56, 239, 125, 0.2);
}

.status-indicator.sending {
  animation: status-pulse 0.8s ease-in-out infinite;
}

@keyframes status-pulse {
  0%, 100% { box-shadow: 0 0 0 2px rgba(233, 69, 96, 0.2); }
  50% { box-shadow: 0 0 0 6px rgba(233, 69, 96, 0.1); background: #e94560; }
}

.status-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.status-label {
  font-size: 10px;
  color: #8899aa;
  text-transform: uppercase;
  letter-spacing: 0.5px;
}

.status-value {
  font-size: 13px;
  font-weight: 600;
  color: #e0e0e0;
}

.info-box {
  margin-top: 14px;
  padding: 12px;
  background: #0f1626;
  border: 1px solid rgba(56, 239, 125, 0.2);
  border-radius: 8px;
}

.info-row {
  display: flex;
  justify-content: space-between;
  padding: 4px 0;
  font-size: 12px;
}

.info-row span:first-child {
  color: #8899aa;
}

.info-value {
  color: #38ef7d;
  font-family: monospace;
  font-weight: 500;
}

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
</style>
