// 端到端验证：在 Node 里加载真实 .wasm，处理测试图
import { initSync, apply_filter, crop, rotate, mosaic_region, brush } from './web/wasm/image_filters.js';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));

// 1. 加载 .wasm 二进制（同步，无需 HTTP）
const wasmBytes = readFileSync(join(here, 'web/wasm/image_filters_bg.wasm'));
initSync(wasmBytes);
console.log('✅ wasm 模块已实例化');

// 2. 读测试图
const input = readFileSync(join(here, 'test.jpg'));
console.log('输入图片:', input.length, 'bytes');

// 3. 对每个滤镜跑一遍，验证输出
const filters = [
  'grayscale', 'invert', 'sepia', 'brightness', 'contrast', 'saturation',
  'temperature', 'hue', 'blur', 'gaussian_blur', 'sharpen', 'edges',
  'oil', 'cartoon', 'sketch', 'pixelate', 'mosaic', 'halftone', 'vignette',
  'noise', 'rotate90', 'mirror_h', 'mirror_v',
];

let allOk = true;
for (const f of filters) {
  const t0 = performance.now();
  const out = apply_filter(input, f, 50);
  const dt = (performance.now() - t0).toFixed(1);
  const isPng = out.length > 8 &&
    out[0] === 0x89 && out[1] === 0x50 && out[2] === 0x4e && out[3] === 0x47;
  if (!isPng) { allOk = false; console.log(`❌ ${f}: 输出不是 PNG (${out.length} bytes)`); }
  else { console.log(`✅ ${f}: ${out.length} bytes, ${dt} ms`); }
  // 存几张代表图供查看
  if (['grayscale', 'edges', 'oil', 'cartoon', 'mosaic', 'sketch', 'halftone',
       'vignette', 'noise', 'gaussian_blur'].includes(f)) {
    writeFileSync(join(here, `out-${f}.png`), out);
  }
}

console.log(allOk ? '\n全部滤镜通过 ✅' : '\n有滤镜失败 ❌');

// ── 编辑功能端到端测试 ──
console.log('\n── 编辑功能 ──');
const isPng = (b) => b.length > 8 && b[0] === 0x89 && b[1] === 0x50;

// 裁剪 400x400 区域
let out = crop(input, 100, 100, 400, 400);
console.log(`${isPng(out) ? '✅' : '❌'} crop: ${out.length} bytes`);

// 任意角度旋转 30°
out = rotate(input, 30);
console.log(`${isPng(out) ? '✅' : '❌'} rotate(30°): ${out.length} bytes`);

// 局部马赛克
out = mosaic_region(input, 300, 300, 200, 200, 8);
console.log(`${isPng(out) ? '✅' : '❌'} mosaic_region: ${out.length} bytes`);

// 局部画笔（灰度）
out = brush(input, 'grayscale', 50, [600, 601, 602], [400, 400, 400], 20);
console.log(`${isPng(out) ? '✅' : '❌'} brush(grayscale): ${out.length} bytes`);

writeFileSync(join(here, 'out-edit.png'), rotate(input, 30));
console.log('已生成 out-edit.png (旋转30°预览)');
