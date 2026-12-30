import init, {
  apply_filter, crop, rotate, mosaic_region, brush, replace_background,
} from './wasm/image_filters.js';

// 滤镜定义：id 对应 Rust 端的 match 分支
const FILTERS = [
  { id: 'none',      name: '原图',     emoji: '🖼️', group: '基础', adjustable: false },
  { id: 'grayscale', name: '灰度',     emoji: '🌑', group: '基础', adjustable: false },
  { id: 'invert',    name: '反色',     emoji: '🌈', group: '基础', adjustable: false },
  { id: 'sepia',     name: '复古',     emoji: '📷', group: '基础', adjustable: false },
  { id: 'brightness',name: '亮度',     emoji: '🔆', group: '基础', adjustable: true },
  { id: 'contrast',  name: '对比度',   emoji: '🎛️', group: '基础', adjustable: true },
  { id: 'saturation',name: '饱和度',   emoji: '🎚️', group: '基础', adjustable: true },
  { id: 'temperature',name:'色温',     emoji: '🌡️', group: '基础', adjustable: true },
  { id: 'hue',       name: '色相',     emoji: '🎡', group: '基础', adjustable: true },
  { id: 'blur',      name: '模糊',     emoji: '💧', group: '模糊与锐化', adjustable: true },
  { id: 'gaussian_blur', name:'高斯模糊', emoji:'🌫️', group:'模糊与锐化', adjustable: true },
  { id: 'sharpen',   name: '锐化',     emoji: '✨', group: '模糊与锐化', adjustable: true },
  { id: 'edges',     name: '边缘检测', emoji: '🖊️', group: '模糊与锐化', adjustable: false },
  { id: 'oil',       name: '油画',     emoji: '🎨', group: '艺术效果', adjustable: true },
  { id: 'cartoon',   name: '卡通化',   emoji: '🧸', group: '艺术效果', adjustable: false },
  { id: 'sketch',    name: '素描',     emoji: '✏️', group: '艺术效果', adjustable: false },
  { id: 'pixelate',  name: '像素化',   emoji: '👾', group: '艺术效果', adjustable: true },
  { id: 'mosaic',    name: '马赛克',   emoji: '🔲', group: '艺术效果', adjustable: true },
  { id: 'halftone',  name: '半色调',   emoji: '🔘', group: '艺术效果', adjustable: true },
  { id: 'vignette',  name: '晕影',     emoji: '🌗', group: '艺术效果', adjustable: true },
  { id: 'noise',     name: '噪点',     emoji: '📺', group: '艺术效果', adjustable: true },
  { id: 'rotate90',  name: '旋转90°',  emoji: '🔄', group: '几何变换', adjustable: false },
  { id: 'mirror_h',  name: '水平镜像', emoji: '↔️', group: '几何变换', adjustable: false },
  { id: 'mirror_v',  name: '垂直镜像', emoji: '↕️', group: '几何变换', adjustable: false },
];

const HINTS = {
  crop: '在图上拖出要保留的区域，松手即裁剪',
  rotate: '拖动角度滑块预览，点「应用旋转」确认',
  mosaic: '在图上拖出要打码的区域，松手即打码',
  brush: '在图上涂抹，松手后对涂抹区域应用所选滤镜',
  background: '选择底色和容差，点「换底」。适合纯色背景的证件照',
};

const state = {
  originalBytes: null,
  workingBytes: null,
  originalUrl: null,
  width: 0,
  height: 0,
  current: 'none',
  intensity: 50,
  editMode: null,          // null | 'crop' | 'rotate' | 'mosaic' | 'brush'
  selStart: null,
  selEnd: null,            // 自然坐标选区
  brushFilter: 'grayscale',
  brushRadius: 20,
  strokes: [],             // 画笔点（自然坐标）
  rotateAngle: 0,
  dragging: false,
  painting: false,
};

const $ = (id) => document.getElementById(id);
const blobUrl = (bytes, type = 'image/png') =>
  URL.createObjectURL(new Blob([bytes], { type }));
const revoke = (u) => { if (u) URL.revokeObjectURL(u); };
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

let resultUrl = null;      // 效果图 blob url
let toastTimer = null;

function toast(msg) {
  const t = $('toast');
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), 2500);
}

// ─────────────────────────────────────────────
// 缩放 / 平移
// ─────────────────────────────────────────────

const zoomState = { z: 1, x: 0, y: 0, panning: false, startX: 0, startY: 0 };

function applyZoom() {
  const img = $('img-filtered');
  img.style.transform = `translate(${zoomState.x}px, ${zoomState.y}px) scale(${zoomState.z})`;
  $('zoom-value').textContent = Math.round(zoomState.z * 100) + '%';
}
function resetZoom() {
  zoomState.z = 1;
  zoomState.x = 0;
  zoomState.y = 0;
  applyZoom();
}

// ─────────────────────────────────────────────
// 撤销 / 重做（编辑历史栈）
// ─────────────────────────────────────────────

const history = {
  stack: [],   // [{bytes, width, height}]
  index: 0,
  max: 20,     // 最多保留 20 步，避免占用过多内存
};

function pushHistory(bytes, width, height) {
  history.stack = history.stack.slice(0, history.index + 1); // 丢弃重做分支
  history.stack.push({ bytes, width, height });
  if (history.stack.length > history.max) history.stack.shift();
  history.index = history.stack.length - 1;
  updateHistoryButtons();
}

function undo() {
  if (history.index <= 0) return;
  history.index--;
  restoreFromHistory();
}

function redo() {
  if (history.index >= history.stack.length - 1) return;
  history.index++;
  restoreFromHistory();
}

function restoreFromHistory() {
  const s = history.stack[history.index];
  state.workingBytes = s.bytes;
  state.width = s.width;
  state.height = s.height;
  state.current = 'none';
  setMode(null);
  resetZoom();
  render();
  updateHistoryButtons();
}

function updateHistoryButtons() {
  $('btn-undo').disabled = history.index <= 0;
  $('btn-redo').disabled = history.index >= history.stack.length - 1;
}

// ─────────────────────────────────────────────
// 渲染
// ─────────────────────────────────────────────

// 当前所见 = 滤镜预览（滤镜作用于工作图）
function getPreviewBytes() {
  if (state.current === 'none') return state.workingBytes;
  return apply_filter(state.workingBytes, state.current, state.intensity);
}

function render() {
  if (!state.workingBytes) return;
  const t0 = performance.now();
  const bytes = getPreviewBytes();
  const dt = (performance.now() - t0).toFixed(0);
  revoke(resultUrl);
  resultUrl = blobUrl(bytes);
  $('img-filtered').src = resultUrl;
  $('info-filtered').textContent =
    `${state.width} × ${state.height}${state.current !== 'none' ? ` · 滤镜耗时 ${dt} ms` : ''}`;
}

// 提交一次编辑：用结果替换工作图，重置滤镜与编辑模式
async function commitWorking(newBytes) {
  const url = blobUrl(newBytes);
  const dims = await imageDims(url);
  revoke(url);
  state.workingBytes = newBytes;
  state.width = dims.w;
  state.height = dims.h;
  state.current = 'none';
  pushHistory(newBytes, dims.w, dims.h); // 记录历史，可撤销
  setMode(null);
  resetZoom();
  render();
}

function imageDims(url) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve({ w: img.naturalWidth, h: img.naturalHeight });
    img.onerror = reject;
    img.src = url;
  });
}

// ─────────────────────────────────────────────
// 坐标映射：屏幕坐标 → 图片自然坐标
// ─────────────────────────────────────────────

function toImageCoords(clientX, clientY) {
  const img = $('img-filtered');
  const rect = img.getBoundingClientRect();
  const x = (clientX - rect.left) / rect.width * state.width;
  const y = (clientY - rect.top) / rect.height * state.height;
  return {
    x: clamp(Math.round(x), 0, state.width - 1),
    y: clamp(Math.round(y), 0, state.height - 1),
  };
}

// ─────────────────────────────────────────────
// 编辑模式
// ─────────────────────────────────────────────

function setMode(mode) {
  state.editMode = mode;
  if (mode !== null) resetZoom(); // 编辑时复位缩放，保证坐标/选区对齐
  state.selStart = state.selEnd = null;
  state.strokes = [];
  state.painting = false;
  state.dragging = false;
  $('selection').style.display = 'none';
  clearOverlay();

  $('rotate-opts').hidden = mode !== 'rotate';
  $('brush-opts').hidden = mode !== 'brush';
  $('bg-opts').hidden = mode !== 'background';
  $('edit-cancel').hidden = mode === null;
  $('edit-hint').textContent = HINTS[mode] || '';

  document.querySelectorAll('.edit-btn').forEach((b) =>
    b.classList.toggle('active', b.dataset.mode === mode));

  const stage = $('stage');
  stage.classList.toggle('editing', mode !== null);
  stage.classList.toggle('mode-crop', mode === 'crop');
  stage.classList.toggle('mode-mosaic', mode === 'mosaic');
  stage.classList.toggle('mode-brush', mode === 'brush');
}

// 选框绘制
function updateSelection() {
  if (!state.selStart || !state.selEnd) return;
  const img = $('img-filtered');
  const r = img.getBoundingClientRect();
  const sx = (p) => p.x / state.width * r.width;
  const sy = (p) => p.y / state.height * r.height;
  const x1 = sx(state.selStart), y1 = sy(state.selStart);
  const x2 = sx(state.selEnd), y2 = sy(state.selEnd);
  const sel = $('selection');
  sel.style.left = Math.min(x1, x2) + 'px';
  sel.style.top = Math.min(y1, y2) + 'px';
  sel.style.width = Math.abs(x2 - x1) + 'px';
  sel.style.height = Math.abs(y2 - y1) + 'px';
  sel.style.display = 'block';
}

// 画笔覆盖层
function clearOverlay() {
  const c = $('overlay');
  const ctx = c.getContext('2d');
  ctx.clearRect(0, 0, c.width, c.height);
}
function drawBrushPoint(p) {
  const c = $('overlay');
  const ctx = c.getContext('2d');
  const r = state.brushRadius / state.width * c.width; // 笔刷半径 → 画布坐标
  ctx.fillStyle = 'rgba(255,255,255,0.35)';
  ctx.beginPath();
  ctx.arc(p.x / state.width * c.width, p.y / state.height * c.height, r, 0, Math.PI * 2);
  ctx.fill();
}
function syncOverlay() {
  const img = $('img-filtered');
  const c = $('overlay');
  c.width = img.clientWidth;
  c.height = img.clientHeight;
}
// 图片加载完成后同步覆盖层尺寸
function attachSync() {
  const img = $('img-filtered');
  img.addEventListener('load', syncOverlay);
}

// ─────────────────────────────────────────────
// 编辑提交
// ─────────────────────────────────────────────

function rectFromSelection() {
  if (!state.selStart || !state.selEnd) return null;
  const x = Math.min(state.selStart.x, state.selEnd.x);
  const y = Math.min(state.selStart.y, state.selEnd.y);
  const w = Math.abs(state.selEnd.x - state.selStart.x);
  const h = Math.abs(state.selEnd.y - state.selStart.y);
  return { x, y, w, h };
}

async function commitCrop() {
  const r = rectFromSelection();
  if (!r || r.w < 2 || r.h < 2) { toast('选区太小'); return; }
  const out = crop(getPreviewBytes(), r.x, r.y, r.w, r.h);
  await commitWorking(out);
}

async function commitMosaic() {
  const r = rectFromSelection();
  if (!r || r.w < 1 || r.h < 1) return;
  const out = mosaic_region(getPreviewBytes(), r.x, r.y, r.w, r.h, 8);
  await commitWorking(out);
}

async function commitBrush() {
  if (state.strokes.length === 0) return;
  const xs = state.strokes.map((p) => p.x);
  const ys = state.strokes.map((p) => p.y);
  const out = brush(
    getPreviewBytes(), state.brushFilter, state.intensity, xs, ys, state.brushRadius
  );
  await commitWorking(out);
}

// ─────────────────────────────────────────────
// 滤镜选择
// ─────────────────────────────────────────────

function selectFilter(id) {
  state.current = id;
  const meta = FILTERS.find((f) => f.id === id);
  $('filter-label').textContent = meta && id !== 'none' ? `· ${meta.name}` : '';
  document.querySelectorAll('.filter-btn').forEach((b) =>
    b.classList.toggle('active', b.dataset.id === id));
  $('slider-row').hidden = !(meta && meta.adjustable);
  setMode(null); // 选滤镜时退出编辑模式
  render();
}

function buildFilters() {
  const wrap = $('filters');
  let currentGroup = null;
  FILTERS.forEach((f) => {
    if (f.group !== currentGroup) {
      currentGroup = f.group;
      const h = document.createElement('div');
      h.className = 'filter-group';
      h.textContent = f.group;
      wrap.appendChild(h);
    }
    const btn = document.createElement('button');
    btn.className = 'filter-btn';
    btn.dataset.id = f.id;
    btn.innerHTML = `<span class="f-emoji">${f.emoji}</span><span class="f-name">${f.name}</span>`;
    btn.addEventListener('click', () => selectFilter(f.id));
    wrap.appendChild(btn);
  });
}

function buildBrushFilterSelect() {
  const sel = $('brush-filter');
  FILTERS.filter((f) => f.id !== 'none').forEach((f) => {
    const o = document.createElement('option');
    o.value = f.id;
    o.textContent = `${f.emoji} ${f.name}`;
    sel.appendChild(o);
  });
  sel.value = 'grayscale';
}

// ─────────────────────────────────────────────
// 图片加载
// ─────────────────────────────────────────────

async function loadFile(file) {
  if (!file || !file.type.startsWith('image/')) { toast('请选择图片文件'); return; }
  const buf = await file.arrayBuffer();
  const bytes = new Uint8Array(buf);
  state.originalBytes = bytes;
  state.workingBytes = bytes;

  revoke(state.originalUrl);
  state.originalUrl = URL.createObjectURL(file);
  const img = new Image();
  img.onload = () => {
    state.width = img.naturalWidth;
    state.height = img.naturalHeight;
    $('img-original').src = state.originalUrl;
    $('info-original').textContent =
      `${state.width} × ${state.height} · ${(file.size / 1024).toFixed(0)} KB`;
    $('dropzone').hidden = true;
    $('editor').hidden = false;
    $('btn-download').disabled = false;
    $('btn-reset').disabled = false;
    // 初始化历史栈（第一项为原图）
    history.stack = [{ bytes, width: state.width, height: state.height }];
    history.index = 0;
    updateHistoryButtons();
    setMode(null);
    selectFilter('none');
    resetZoom();
  };
  img.src = state.originalUrl;
}

// ─────────────────────────────────────────────
// 鼠标交互
// ─────────────────────────────────────────────

function setupMouse() {
  const stage = $('stage');

  stage.addEventListener('mousedown', (e) => {
    e.preventDefault();

    // 非编辑模式：放大后可拖拽平移
    if (!state.editMode) {
      if (zoomState.z > 1.01) {
        zoomState.panning = true;
        zoomState.startX = e.clientX - zoomState.x;
        zoomState.startY = e.clientY - zoomState.y;
      }
      return;
    }

    const p = toImageCoords(e.clientX, e.clientY);
    if (state.editMode === 'crop' || state.editMode === 'mosaic') {
      state.dragging = true;
      state.selStart = p;
      state.selEnd = p;
      updateSelection();
    } else if (state.editMode === 'brush') {
      state.painting = true;
      state.strokes = [p];
      drawBrushPoint(p);
    }
  });

  document.addEventListener('mousemove', (e) => {
    if (zoomState.panning) {
      zoomState.x = e.clientX - zoomState.startX;
      zoomState.y = e.clientY - zoomState.startY;
      applyZoom();
      return;
    }
    if (!state.editMode) return;
    const p = toImageCoords(e.clientX, e.clientY);

    if (state.dragging && (state.editMode === 'crop' || state.editMode === 'mosaic')) {
      state.selEnd = p;
      updateSelection();
    } else if (state.painting && state.editMode === 'brush') {
      state.strokes.push(p);
      drawBrushPoint(p);
    }
  });

  document.addEventListener('mouseup', () => {
    if (zoomState.panning) {
      zoomState.panning = false;
      return;
    }
    if (state.dragging) {
      state.dragging = false;
      if (state.editMode === 'crop') commitCrop();
      else if (state.editMode === 'mosaic') commitMosaic();
    }
    if (state.painting) {
      state.painting = false;
      if (state.editMode === 'brush') commitBrush();
    }
  });

  // 滚轮缩放
  stage.addEventListener('wheel', (e) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    zoomState.z = clamp(zoomState.z * factor, 0.5, 8);
    applyZoom();
  }, { passive: false });

  // 双击复位
  stage.addEventListener('dblclick', () => resetZoom());
}

// ─────────────────────────────────────────────
// 启动
// ─────────────────────────────────────────────

async function main() {
  await init();
  buildFilters();
  buildBrushFilterSelect();
  attachSync();
  setupMouse();
  selectFilter('none');

  // 上传
  $('btn-upload').addEventListener('click', () => $('file-input').click());
  $('dz-click').addEventListener('click', () => $('file-input').click());
  $('file-input').addEventListener('change', (e) => {
    if (e.target.files[0]) loadFile(e.target.files[0]);
  });

  // 拖拽
  const dz = $('dropzone');
  ['dragover', 'dragenter'].forEach((ev) =>
    dz.addEventListener(ev, (e) => { e.preventDefault(); dz.classList.add('dragging'); }));
  ['dragleave', 'drop'].forEach((ev) =>
    dz.addEventListener(ev, (e) => { e.preventDefault(); dz.classList.remove('dragging'); }));
  dz.addEventListener('drop', (e) => {
    if (e.dataTransfer.files[0]) loadFile(e.dataTransfer.files[0]);
  });

  // 强度滑块
  $('intensity').addEventListener('input', (e) => {
    state.intensity = parseInt(e.target.value, 10);
    $('intensity-value').textContent = state.intensity;
    render();
  });

  // 编辑工具按钮
  document.querySelectorAll('.edit-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const mode = btn.dataset.mode;
      setMode(state.editMode === mode ? null : mode);
      if (mode === 'rotate') { state.rotateAngle = 0; $('rotate-angle').value = 0; $('rotate-angle-value').textContent = '0°'; }
    });
  });

  // 旋转
  $('rotate-angle').addEventListener('input', (e) => {
    state.rotateAngle = parseInt(e.target.value, 10);
    $('rotate-angle-value').textContent = state.rotateAngle + '°';
    const out = rotate(getPreviewBytes(), state.rotateAngle);
    revoke(resultUrl);
    resultUrl = blobUrl(out);
    $('img-filtered').src = resultUrl;
  });
  $('rotate-apply').addEventListener('click', async () => {
    await commitWorking(rotate(getPreviewBytes(), state.rotateAngle));
  });

  // 画笔选项
  $('brush-filter').addEventListener('change', (e) => { state.brushFilter = e.target.value; });
  $('brush-radius').addEventListener('input', (e) => {
    state.brushRadius = parseInt(e.target.value, 10);
    $('brush-radius-value').textContent = state.brushRadius;
  });

  // 换底
  document.querySelectorAll('.bg-preset').forEach((btn) => {
    btn.addEventListener('click', () => {
      const rgb = btn.dataset.color.split(',').map(Number);
      const hex = '#' + rgb.map((n) => n.toString(16).padStart(2, '0')).join('');
      $('bg-color').value = hex;
      document.querySelectorAll('.bg-preset').forEach((b) => b.classList.toggle('active', b === btn));
    });
  });
  $('bg-color').addEventListener('input', () => {
    document.querySelectorAll('.bg-preset').forEach((b) => b.classList.remove('active'));
  });
  $('bg-tolerance').addEventListener('input', (e) => {
    $('bg-tolerance-value').textContent = e.target.value;
  });
  $('bg-apply').addEventListener('click', async () => {
    const hex = $('bg-color').value;
    const r = parseInt(hex.slice(1, 3), 16);
    const g = parseInt(hex.slice(3, 5), 16);
    const b = parseInt(hex.slice(5, 7), 16);
    const tolerance = parseInt($('bg-tolerance').value, 10);
    const out = replace_background(getPreviewBytes(), r, g, b, tolerance);
    await commitWorking(out);
  });

  // 取消编辑
  $('edit-cancel').addEventListener('click', () => setMode(null));

  // 缩放按钮
  $('zoom-in').addEventListener('click', () => {
    zoomState.z = clamp(zoomState.z * 1.25, 0.5, 8);
    applyZoom();
  });
  $('zoom-out').addEventListener('click', () => {
    zoomState.z = clamp(zoomState.z / 1.25, 0.5, 8);
    applyZoom();
  });
  $('zoom-reset').addEventListener('click', resetZoom);

  // 重置（回到原图，可撤销）
  $('btn-reset').addEventListener('click', async () => {
    if (!state.originalBytes) return;
    state.intensity = 50;
    $('intensity').value = 50;
    $('intensity-value').textContent = 50;
    await commitWorking(state.originalBytes);
  });

  // 撤销 / 重做
  $('btn-undo').addEventListener('click', undo);
  $('btn-redo').addEventListener('click', redo);

  // 快捷键 + 灯箱关闭
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !$('lightbox').hidden) {
      $('lightbox').hidden = true;
      return;
    }
    if (e.ctrlKey || e.metaKey) {
      const k = e.key.toLowerCase();
      if (k === 'z') {
        e.preventDefault();
        if (e.shiftKey) redo(); else undo();
      } else if (k === 'y') {
        e.preventDefault();
        redo();
      }
    }
  });

  // 原图点击放大预览
  $('img-original').addEventListener('click', () => {
    if (!state.originalUrl) return;
    $('lightbox-img').src = state.originalUrl;
    $('lightbox').hidden = false;
  });
  $('lightbox').addEventListener('click', () => { $('lightbox').hidden = true; });

  // 下载
  $('btn-download').addEventListener('click', () => {
    if (!resultUrl) return;
    const a = document.createElement('a');
    a.href = resultUrl;
    a.download = `result-${Date.now()}.png`;
    a.click();
  });
}

main().catch((err) => {
  document.body.innerHTML = '<div style="padding:40px;font-family:monospace">加载 Wasm 失败: ' +
    err + '<br><br>请先在 wasm-lib/ 目录执行:<br>' +
    '<code>wasm-pack build --target web --out-dir ../web/wasm</code></div>';
});
