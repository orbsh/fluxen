// splatviewer —— ADR 0007 模块契约的纯 JS 实现：three.js + GaussianSplats3D
// 的高斯泼溅查看器。宿主只认四个导出（mount/update/resize/unmount），数据区
// 数据区语义归本模块：
//
//   { "assets": { "scene": "/assets/splatviewer/truck.ksplat" },
//     "camera": { "up": [..], "position": [..], "lookAt": [..] } }
//
// camera 可选：3DGS 数据集的坐标系朝向各异（多数是 Y 向下），GS3D 的默认
// 相机（[0,10,15] 看向原点、up=[0,1,0]）常常是歪斜的，需按场景给出。
// 单场景展示（最新 key 生效，重复发送同 URL 幂等跳过）。three.js 与
// @mkkellogg/gaussian-splats-3d 走 CDN（esm.sh）**按需加载**——模块求值本身
// 零下载，库到 mount() 才拉；本模块零构建。
// 产物部署：本文件复制到 examples/renderer/assets/splatviewer/index.js 即可
// （模块纯 JS，无 wasm 产物）。

// 宿主经动态 import 加载本模块，import() 的相对说明符按本文件 URL 解析，
// 故裸包名需要运行时 import map 或完整 URL。这里直接用完整 CDN URL，
// 不依赖页面级 import map（宿主页面无 <script type="importmap"> 的控制权）。
import { decode } from "./acc.js";

const THREE_URL = "https://esm.sh/three@0.170.0";
const GS3D_URL = "https://esm.sh/@mkkellogg/gaussian-splats-3d@0.4.7?deps=three@0.170.0";

// 库按需加载（2026-10-14）：模块顶层的 await import 会让"本文件被 import"
// 直接等于"拉 three.js + GS3D"，与"用到才加载"相悖——模块求值现在零下载，
// 到 mount() 才拉。宿主那边已把 import 推迟到载荷非空（空载荷的 addon 宿主
// 一个字节都不请求），这里再收一道。three 显式拉一次是为了让 GS3D 内部的
// 那份 three 命中同一个版本（?deps 钉的就是它）。
let libs = null;
function ensureLibs() {
  if (!libs) {
    libs = Promise.all([import(THREE_URL), import(GS3D_URL)]).then(([three, gs3d]) => ({
      THREE: three,
      GS3D: gs3d,
    }));
  }
  return libs;
}

const scenes = new Map(); // ctx -> { viewer, el, url, count, started, loaded }
// 单调递增的实例号：用 scenes.size+1 会在 unmount 之后撞号（存活实例 2、
// size 回落到 1，下一个 mount 又拿到 2），两个宿主会共用同一 scene 条目。
let nextCtx = 1;

// Viewer 自持渲染循环（selfDrivenMode）与相机控制（内置 orbit），自建 canvas
// 挂进 rootElement。注意不能用 DropInViewer——那是 three.js Group（场景对象），
// 不是 DOM 元素。
async function loadScene(ctx, url) {
  const s = scenes.get(ctx);
  // 幂等集按实例存：模块级 Set 会让"两个 box 用同一场景"或"卸了再挂同一
  // 场景"永远加载不上（第二处直接跳过）
  if (!s || s.loaded.has(url)) return;
  s.loaded.add(url);
  const abs = new URL(url, document.baseURI).href;
  try {
    // 换场景 = 先摘旧的再挂新的：addSplatScene 是追加语义，直接 add 会让
    // 多个场景叠在同一个 viewer 里（truck + bonsai 互相穿插），与"换 URL
    // 切场景"的声明不符。removeSplatScenes 收下标数组，null 会直接抛
    // （内部对入参做 for..of），所以按本实例已挂的场景数生成下标。
    if (s.count > 0) {
      await s.viewer.removeSplatScenes([...Array(s.count).keys()], false);
      s.count = 0;
    }
    await s.viewer.addSplatScene(abs, {
      splatAlphaRemovalThreshold: 5,
      showLoadingUI: true,
    });
    s.count += 1;
    // selfDrivenMode 的渲染循环必须显式 start()：init() 不启动它，漏掉
    // 就是画布永远是空白（GS3D 内部没有任何地方调用 this.start()）。
    if (!s.started) {
      s.viewer.start();
      s.started = true;
    }
  } catch (e) {
    console.warn("splatviewer: load failed", url, e);
    s.loaded.delete(url); // 失败可重试（下次 update 同 URL 再进）
  }
}

export async function mount(el, data /* ArrayBuffer(acc 值层) */, _host) {
  // 数据区是 acc 值层的 {assets:{...}}（ADR 0080）；解码用 ./acc.js。
  const spec = decode(new Uint8Array(data));
  const assets = (spec && spec.assets) || {};

  // 库在这里才下载（模块求值零下载）：宿主 import 本模块 ≠ 拉 three.js。
  const { GS3D: GaussianSplats3D } = await ensureLibs();

  el.replaceChildren();
  const host = document.createElement("div");
  host.style.width = "100%";
  host.style.height = "100%";
  host.style.position = "relative";
  el.appendChild(host);

  const viewer = new GaussianSplats3D.Viewer({
    rootElement: host,
    selfDrivenMode: true,
    // gpuAcceleratedSort: true 在本机（含 headless 与用户的真机浏览器）会让
    // 场景"加载成功但一帧不画"：splat 数据全部就位（splatCount/visible 正常、
    // rAF 一直在跑），但 renderer.info.render.calls 恒为 0 —— GPU 排序路径
    // 没产出排好序的索引缓冲，绘制被跳过，画布全透明（透出宿主背景，看起来
    // 像"空白"）。改 CPU 排序（sort worker）后立刻正常出图。
    gpuAcceleratedSort: false,
    antialiased: false,
    showLoadingUI: true,
    dynamicScene: false,
    sharedMemoryForWorkers: false,
  });
  viewer.init();

  const ctx = nextCtx++;
  scenes.set(ctx, { viewer, el, url: null, count: 0, started: false, loaded: new Set() });
  // 初始数据区可能已经带着相机参数（挂载前槽里就有值），先应用一次
  applyCamera(ctx, spec && spec.camera);
  // 消费初始资产（通常为空挂载，url 后续 update 到达）
  for (const [k, v] of Object.entries(assets)) {
    if (typeof v === "string") {
      scenes.get(ctx).url = v;
      loadScene(ctx, v);
    }
  }
  return ctx;
}

export function update(ctx, data) {
  const s = scenes.get(ctx);
  if (!s) return;
  const spec = decode(new Uint8Array(data));
  const assets = (spec && spec.assets) || {};
  applyCamera(ctx, spec && spec.camera);
  for (const [k, v] of Object.entries(assets)) {
    if (typeof v === "string") {
      if (s.url !== v) {
        s.url = v;
        loadScene(ctx, v);
      }
    }
  }
}

// 相机参数（数据区可选）：`{ camera: { up:[x,y,z], position:[x,y,z], lookAt:[x,y,z] } }`
// GS3D 的默认相机是 position [0,10,15] / lookAt [0,0,0] / up [0,1,0]，而 3DGS
// 数据集普遍是 Y 向下的坐标系——默认视角因此常常歪斜甚至倒置。官方 demo 对
// 每个场景都硬编码了这三个值（见 GaussianSplats3D/demo/<scene>.html），本模块
// 把它们做成数据区参数，由生产者按场景给出。
function applyCamera(ctx, cam) {
  const s = scenes.get(ctx);
  if (!s || !cam || typeof cam !== "object") return;
  const v = s.viewer;
  const set3 = (vec, arr) => {
    if (vec && Array.isArray(arr) && arr.length === 3) vec.set(arr[0], arr[1], arr[2]);
  };
  set3(v.camera.up, cam.up);
  set3(v.camera.position, cam.position);
  if (Array.isArray(cam.lookAt) && cam.lookAt.length === 3) {
    set3(v.controls && v.controls.target, cam.lookAt);
    v.camera.lookAt(cam.lookAt[0], cam.lookAt[1], cam.lookAt[2]);
  }
  if (v.controls && typeof v.controls.update === "function") v.controls.update();
}

export function resize(_ctx, _w, _h) {
  // DropInViewer 自监听容器尺寸（ResizeObserver 内置），无需转发。
}

export function unmount(ctx) {
  const s = scenes.get(ctx);
  if (!s) return;
  scenes.delete(ctx);
  try { s.viewer.dispose(); } catch (_e) { /* 已释放 */ }
  s.el.replaceChildren();
}
