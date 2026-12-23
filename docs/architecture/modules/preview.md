# 文件预览模块

文件页预览沿用文件浏览会话的 `serial + generation` 身份，不创建第二套设备会话。

## 数据链路

```text
FileView 适配器
    ↓ PreviewContext DTO
PreviewPane / PreviewDialog
    ↓ files.preview.open
Tauri preview_runs
    ↓
yohu-files::PreviewService
    ├── SafetyRoot + readlink -f 复核
    ├── RemoteEntry 普通文件确认
    ├── 格式与单项上限
    └── TransferRunner → cache/previews
    ↓ preview/progress + files.preview.get
PreviewPane
    ├── 纯文本节点
    └── convertFileSrc(cache_path) → 图片 / 音频 / 视频
```

## 首版行为

- 文本最多读取 2 MiB，支持 UTF-8、UTF-8 BOM、UTF-16LE 和 UTF-16BE。
- HTML、Markdown 和 XML 经安全文本转换后展示，XML 在前端文档模型中按标签重建层级行。
- JSON、YAML、TOML 和常见源码使用 lowlight 输出虚拟节点树做语法高亮，512 KiB 以上代码回退纯文本。
- 代码格式保留原始换行、缩进和空行。代码区按固定行高的虚拟视口只挂载可见行，行号固定，长行保持 no-wrap 横向滚动。
- 图片、音频和视频先完整拉取到缓存，再交给原生 WebView 控件。
- 新选择会取消旧任务。旧任务事件用任务号、设备序列号和浏览世代过滤。
- 只允许产品家园 `cache/previews` 目录进入 Tauri asset protocol。
- 完成缓存保留 24 小时，总量限制 2 GiB，按修改时间淘汰旧文件，启动时清理孤儿 `.part`。
- 预览组件不读取 `listingStore`。文件页只组装 `PreviewContext`，应用内预览弹窗复用同一组件和协议 DTO。
- 文件列表与预览栏由 UI 层 `YoSplitView` 统一持有三轨几何。分隔器支持指针、键盘和边界约束，文件列表模块不再维护 stage grid 或隐式折叠槽。
- 点击预览面板的“弹窗预览”会在同一窗口的 `YoDialog` 中放大当前预览（`PreviewDialog`），不创建新的 Tauri 窗口。弹窗与主面板各自持有独立预览控制器，互不取消。

协议和 P0 决策见 [`ADR-v6-055`](../adr/ADR-v6-055.md) 与 [文件预览模块软件开发计划书](../文件预览模块软件开发计划书.md)。
