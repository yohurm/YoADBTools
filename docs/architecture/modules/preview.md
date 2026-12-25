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
PreviewBody → PreviewContent
    ├── CodePreview → CodeViewport
    └── convertFileSrc(cache_path) → 图片 / 音频 / 视频
```

## 首版行为

- 文本最多读取 2 MiB，支持 UTF-8、UTF-8 BOM、UTF-16LE 和 UTF-16BE。
- HTML 和 Markdown 经安全文本转换后展示。代码和 XML 仅统一换行符，保留空行、缩进、实体与 CDATA。
- 图片、音频和视频先完整拉取到缓存，再交给原生 WebView 控件。
- 新选择会取消旧任务。旧任务事件用任务号、设备序列号和浏览世代过滤。
- 只允许产品家园 `cache/previews` 目录进入 Tauri asset protocol。
- 完成缓存保留 24 小时，总量限制 2 GiB，按修改时间淘汰旧文件，启动时清理孤儿 `.part`。
- 预览组件不读取 `listingStore`。文件页只组装 `PreviewContext`，应用内预览弹窗复用同一组件和协议 DTO。
- 文件列表与预览栏由 UI 层 `YoSplitView` 统一持有三轨几何。分隔器支持指针、键盘和边界约束，文件列表模块不再维护 stage grid 或隐式折叠槽。
- 点击预览面板的“弹窗预览”会在同一窗口的 `YoDialog` 中放大当前预览（`PreviewDialog`），不创建新的 Tauri 窗口。弹窗与主面板各自持有独立预览控制器，互不取消。

## 代码视图

- `preview-document.ts` 将文本拆成逻辑行。对单行 XML 结构转储生成展示行，限制自动缩进深度，窄栏按可用宽度压缩缩进。已有多行排版、混合正文或指定 `xml:space` 的文档保留源文。
- `preview-highlight.worker.ts` 在后台用 lowlight 整篇分词，按行返回样式与 UTF-16 结束位置，跨行注释保留语义。超过 524,288 个 UTF-16 码元或解析失败时继续显示纯文本。切换文档时终止未完成的解析。
- `CodeViewport` 借鉴 [CodeMirror 的视口分层](https://github.com/codemirror/view/blob/main/src/editorview.ts)。正文和行号共享可见范围、22 像素行高和上下各 8 行缓冲。滚动复用交叠行，横向只移动正文。初始宽度按等宽字体估算，挂载后以实际行宽补足制表符和宽字符。
- 侧栏分开布置元数据和代码区。弹窗标题显示文件名，文本视口使用标题与关闭按钮之间的可用高度，滚动条在该区域内。无选中项时禁用弹窗入口。

协议和 P0 决策见 [`ADR-v6-055`](../adr/ADR-v6-055.md) 与 [文件预览模块软件开发计划书](../文件预览模块软件开发计划书.md)。
