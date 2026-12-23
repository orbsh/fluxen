# 0087 — 一个 3D 查看器入口：按格式分派 mesh worker 或 splat 后端

状态：**Accepted**（2026-12-23，已实现）。Chromium/SwiftShader 实测：统一入口把 `.glb` 交给
OffscreenCanvas mesh worker（拖拽与滚轮都改变画布像素），把 `.ksplat` 交给 splat 后端（出现
three.js canvas 与 GS3D 进度条；故意放一个无效的极小 `.ksplat` 只触发其解码错误，入口本身无
控制台错误）。

## 问题

walkthrough 和示例里以前有两个查看器 URL：网格模型用 `/assets/3dbrowser/index.js`，高斯泼溅用
`/assets/splatviewer/index.js`。生产方必须事先知道文件属于哪种渲染器，尽管资产本身就带着格式信息。

## 决定

1. **`/assets/3dbrowser/index.js` 成为唯一入口。** 它导出原来四个契约函数并维护自己的视图表。
   `mesh.js` 是原网格后端（OffscreenCanvas worker + Rust/three-d wasm）；`../splatviewer/index.js`
   仍是 splat 后端，只在真正挂载 splat 资产时动态 import。

2. **按资产 URL 扩展名检测。** 检查 `data.assets` 的值：`.ksplat`、`.splat`、`.ply`、`.sog` 走
   splat 后端，其余走网格后端（GLB/GLTF/OBJ/STL）。载荷形状不变；两个后端本来就都接受
   `{assets: {name: url}}`。

3. **一个实例只用一个后端，不把两种渲染器塞进同一个上下文。** 载荷种类变化时先 unmount 旧后端
   再 mount 新后端；同种更新直接转发。两个后端各自持有自己的 WebGL 上下文和渲染循环；splat
   暂时仍在主线程，网格查看继续在 OffscreenCanvas worker 里。

4. **输入消息携带入口 ctx id。** mesh 外壳的 drag/pan/wheel/resize/update 消息此前漏了 `ctx`，
   worker 直接丢弃；现在都带上，恢复了 OffscreenCanvas worker 下的视角旋转、平移、双指与滚轮缩放。

## 后果

- walkthrough 与 `16.canvas.splat.yaml` 都指向 `/assets/3dbrowser/index.js`；汽车 `.ksplat` 与
  鞋子 `.glb` 走同一入口自动分派。
- 生产方不再重复声明渲染器；新格式只扩展 `detectKind`。
- splat 后端的主线程加载成本不变；把它也搬进 OffscreenCanvas worker 属后续工作。同一框内混合
  网格与 splat 特意不支持。
