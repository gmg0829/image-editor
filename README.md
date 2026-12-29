# Wasm 图片滤镜编辑器

一个纯网页版的图片滤镜编辑器：**Rust 编写图像处理算法，编译成 WebAssembly，前端 JS 调用**。所有处理都在本地完成，图片绝不上传服务器。

## 功能

### 23 种滤镜（分 4 类）

**基础调色**

| 滤镜 | 说明 | 强度可调 |
|------|------|:---:|
| 🖼️ 原图 | 显示原图 | — |
| 🌑 灰度 | 彩色转黑白（亮度加权） | — |
| 🌈 反色 | 负片效果 | — |
| 📷 复古 | Sepia 老照片暖色调 | — |
| 🔆 亮度 | 变亮 / 变暗 | ✅ |
| 🎛️ 对比度 | 拉大 / 压小明暗差 | ✅ |
| 🎚️ 饱和度 | 颜色鲜艳程度 | ✅ |
| 🌡️ 色温 | 偏暖 / 偏冷 | ✅ |
| 🎡 色相 | 色相旋转（RGB↔HSL） | ✅ |

**模糊与锐化**

| 滤镜 | 说明 | 强度可调 |
|------|------|:---:|
| 💧 模糊 | 盒式模糊（磨皮） | ✅ 调半径 |
| 🌫️ 高斯模糊 | 高斯模糊（边缘更自然） | ✅ 调 σ |
| ✨ 锐化 | 3×3 卷积增强边缘 | ✅ |
| 🖊️ 边缘检测 | Sobel 算子（素描风） | — |

**艺术效果**

| 滤镜 | 说明 | 强度可调 |
|------|------|:---:|
| 🎨 油画 | 邻域主色调平均（油画笔触） | ✅ 调笔触半径 |
| 🧸 卡通化 | 颜色量化 + 边缘描边 | — |
| ✏️ 素描 | 灰度→反相→模糊→颜色减淡 | — |
| 👾 像素化 | 块平均（复古像素风） | ✅ 调块大小 |
| 🔲 马赛克 | 大块 + 瓷砖网格线 | ✅ 调块大小 |
| 🔘 半色调 | 报纸网点效果 | ✅ 调网点间距 |
| 🌗 晕影 | 四周压暗 | ✅ |
| 📺 噪点 | 胶片颗粒 | ✅ |

**几何变换**

| 滤镜 | 说明 |
|------|------|
| 🔄 旋转90° | 顺时针旋转（宽高互换） |
| ↔️ 水平镜像 | 左右翻转 |
| ↕️ 垂直镜像 | 上下翻转 |

### 交互

- 拖拽 / 点击上传图片
- 支持 PNG / JPEG / GIF / WebP / BMP
- 原图与效果图并排对比
- 实时预览，处理耗时显示
- 强度滑块实时调节
- 一键重置、下载 PNG

## 项目结构

```
image-editor/
├── wasm-lib/          # Rust 滤镜库（编译成 .wasm）
│   ├── Cargo.toml
│   └── src/lib.rs     # 12 种滤镜算法
├── web/               # 前端
│   ├── index.html
│   ├── main.js
│   ├── styles.css
│   └── wasm/          # 构建产物（自动生成）
└── README.md
```

## 运行

### 0. 前置

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

### 1. 编译 Rust → Wasm

```bash
cd wasm-lib
wasm-pack build --target web --out-dir ../web/wasm
```

### 2. 启动本地服务器

```bash
cd ../web
python3 -m http.server 8080
# 浏览器打开 http://localhost:8080
```

> ⚠️ `.wasm` 必须通过 HTTP 加载，不能直接 `file://` 打开。

## 算法说明

| 滤镜 | 算法 |
|------|------|
| 灰度 | `L = 0.299R + 0.587G + 0.114B` |
| 模糊 | 可分离盒式模糊，O(w·h)，与半径无关 |
| 高斯模糊 | 可分离高斯卷积，σ 可调，边缘更自然 |
| 锐化 | 3×3 卷积核 `[0,-1,0, -1,5,-1, 0,-1,0]`（强度插值） |
| 边缘检测 | Sobel 算子，`√(Gx²+Gy²)` 梯度幅值 |
| 色相 | RGB ↔ HSL 转换后旋转色相角 |
| 饱和度 | `gray + (v - gray) × s` 亮度保持缩放 |
| 素描 | 灰度 → 反相 → 高斯模糊 → 颜色减淡混合 |
| 油画 | 邻域亮度分 8 桶，取最高频桶的平均色 |
| 卡通化 | 每通道量化到 4 级 + Sobel 边缘描深色 |
| 像素化/马赛克 | 块平均（马赛克另加网格线） |
| 半色调 | 分块平均亮度映射网点半径 |
| 晕影 | 按到中心距离平方压暗边缘 |
| 噪点 | 确定性哈希噪声（xorshift） |

## 性能特点

- 一张 4000×3000（1200 万像素）照片，每个滤镜都在**本地毫秒级**完成
- Wasm 接近原生速度，比纯 JS 快数倍，大图实时可交互
- 所有算法都做了优化：模糊用可分离卷积（O(n) 而非 O(n·r²)），避免卡顿

## 技术要点

- `--target web`：生成浏览器原生 ES 模块，无需打包器
- 数据流：JS `Uint8Array` → Wasm `&[u8]` → Rust `image` 解码 → 滤镜 → PNG 编码 → 返回 `Vec<u8>` → JS Blob → `<img>`
- `Vec<u8>` 在 wasm-bindgen 中自动映射为 `Uint8Array`，零拷贝高效传递

## 打包成 Tauri 桌面应用

项目已包含完整的 Tauri 2 外壳（`src-tauri/`），可打包成跨平台桌面 App。

### 前置依赖

```bash
# 1. Tauri CLI
cargo install tauri-cli --locked

# 2. Linux 系统库（Ubuntu/Debian）
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

### 构建步骤

```bash
cd image-editor

# 1. 编译 Rust → Wasm（前端依赖）
cd wasm-lib && wasm-pack build --target web --out-dir ../web/wasm && cd ..

# 2. 生成图标（用 1024x1024 源图标生成全套，含 icns/ico）
cd src-tauri
cargo tauri icon app-icon.png

# 3. 开发运行（热重载）
cargo tauri dev

# 4. 打发布包（生成 .deb / .rpm / .AppImage / .dmg / .exe 等）
cargo tauri build
```

产物在 `src-tauri/target/release/bundle/` 下。

### 说明

- `frontendDist` 指向 `../web`，即前端静态文件直接打包进桌面应用，无需外部服务器
- 首次构建会下载编译所有 Tauri 依赖，耗时较长（10~20 分钟），之后增量构建很快
- 交叉平台打包（如 Linux 上打 Windows 包）需要额外配置，通常建议在各平台原生构建
