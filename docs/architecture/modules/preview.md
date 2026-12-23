# 文件预览模块

文件页预览沿用文件浏览会话的 `serial + generation` 身份，不创建第二套设备会话。

## 数据链路

```text
FileView 适配器
    ↓ PreviewContext DTO
PreviewPane / PreviewWindow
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
- HTML、Markdown 和 XML 经 `yohu-textparsing` 转为纯文本后展示。
- JSON、YAML、TOML 和常见源码使用 lowlight 输出虚拟节点树做语法高亮，512 KiB 以上代码回退纯文本。
- 代码格式保留原始换行、缩进和空行。HTML、Markdown 和 XML 继续使用安全纯文本转换。
- 图片、音频和视频先完整拉取到缓存，再交给原生 WebView 控件。
- 新选择会取消旧任务。旧任务事件用任务号、设备序列号和浏览世代过滤。
- 只允许产品家园 `cache/previews` 目录进入 Tauri asset protocol。
- 完成缓存保留 24 小时，总量限制 2 GiB，按修改时间淘汰旧文件，启动时清理孤儿 `.part`。
- 预览组件不读取 `listingStore`。文件页只组装 `PreviewContext`，独立预览窗口复用同一组件和协议 DTO。
- 预览栏与文件列表之间使用专用 `YoPaneResizer`，右侧面板按拖动方向计算宽度，支持指针和键盘调整 180 至 520 px。
- 点击预览面板的“在新窗口预览”会创建新的 Tauri `WebviewWindow`。每个窗口拥有独立预览控制器，不共享活动任务。

协议和 P0 决策见 [`ADR-v6-055`](../adr/ADR-v6-055.md) 与 [文件预览模块软件开发计划书](../文件预览模块软件开发计划书.md)。
