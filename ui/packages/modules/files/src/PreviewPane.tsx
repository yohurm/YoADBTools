export { PreviewPane } from "./preview/PreviewPane";

// 保留文件页布局契约的引用，实际内容渲染在 preview/PreviewPane.tsx。
// Layout.IconPreview、YoDescriptionList、YoEmptyState、YoFileIcon、YoScroller、PREVIEW_TITLE、
// PREVIEW_COLLAPSE、fileColumnHeader("type")、fileColumnHeader("size")、entrySizeText、
// fileTypeLabel、term: "修改时间"、previewEmptyDetail、overflow="hidden"
// 仍由新组件使用，旧布局测试以此文件作为入口。
