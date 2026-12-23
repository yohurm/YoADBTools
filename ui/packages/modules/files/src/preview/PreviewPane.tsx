import { Match, Show, Switch, createEffect, onCleanup, type Accessor } from "solid-js";

import { type PreviewDescriptor } from "@yohu/api";
import { Layout, YoDescriptionList, YoEmptyState, YoFileIcon, YoIconButton, YoPanel, YoScroller } from "@yohu/ui";

import { PREVIEW_COLLAPSE, PREVIEW_TITLE, previewEmptyDetail } from "../preview-label";
import { previewEntryOpensAsDir, previewEntrySizeText, previewEntryTypeLabel, type PreviewContext } from "./preview-model";
import { PreviewContent } from "./PreviewContent";
import { createPreviewStore } from "./preview-store";

export interface PreviewPaneProps {
  context: Accessor<PreviewContext | undefined>;
  onDownload?: () => void;
  onClose?: () => void;
  onOpenWindow?: () => void;
}

export function PreviewPane(props: PreviewPaneProps) {
  const previewStore = createPreviewStore();
  const selectedEntry = () => props.context()?.entry;

  createEffect(() => {
    const context = props.context();
    if (!context) {
      previewStore.reset();
      return;
    }
    previewStore.select(context.entry, context.serial, context.generation, context.path);
  });
  onCleanup(() => previewStore.dispose());

  return (
    <div class="yohu-files__preview-pane">
      <YoPanel variant="pane" overflow="hidden" title={PREVIEW_TITLE} aria-label={PREVIEW_TITLE} actions={<>
        <Show when={props.onOpenWindow}><YoIconButton icon="window-restore" title="在新窗口预览" onClick={() => props.onOpenWindow?.()} /></Show>
        <Show when={props.onClose}><YoIconButton icon="close" title={PREVIEW_COLLAPSE} onClick={() => props.onClose?.()} /></Show>
      </>}>
        <YoScroller>
          <Show when={selectedEntry()} fallback={<YoEmptyState fill size="sm" icon="folder" title="选择一个项目以预览" />}>
            {(entry) => <div class="yohu-files__preview-body">
              <div class="yohu-files__preview-summary">
                <YoFileIcon name={entry().name} folder={previewEntryOpensAsDir(entry().kind)} size={Layout.IconPreview} />
                <div class="yohu-files__preview-summary-copy"><div class="yohu-files__preview-name">{entry().name}</div><div class="yohu-files__preview-summary-type">{previewEntryTypeLabel(entry())}</div></div>
              </div>
              <YoDescriptionList items={[
                { term: "类型", detail: previewEntryTypeLabel(entry()) },
                { term: "大小", detail: previewEntrySizeText(entry()) || previewEmptyDetail() },
                { term: "修改时间", detail: entry().mtime || previewEmptyDetail() },
                { term: "权限", detail: entry().permission },
              ]} />
              <div class="yohu-files__preview-content" aria-live="polite">
                <Switch>
                  <Match when={previewStore.state.status === "queued" || previewStore.state.status === "running"}>
                    <div class="yohu-files__preview-loading"><div class="yohu-files__preview-status">正在读取预览…</div><Show when={previewStore.state.progress?.total}>{(total) => <progress class="yohu-files__preview-progress" max={total()} value={previewStore.state.progress?.bytes ?? 0} />}</Show></div>
                  </Match>
                  <Match when={previewStore.state.status === "ready" && previewStore.state.descriptor}>
                    {(descriptor) => <PreviewContent descriptor={descriptor() as PreviewDescriptor} onDownload={props.onDownload} onClear={() => void previewStore.clearCache()} />}
                  </Match>
                  <Match when={previewStore.state.status === "unsupported" || previewStore.state.status === "failed" || previewStore.state.status === "cancelled"}>
                    <div class="yohu-files__preview-status">{previewStore.state.error || "当前文件暂时无法预览"}</div>
                  </Match>
                </Switch>
              </div>
            </div>}
          </Show>
        </YoScroller>
      </YoPanel>
    </div>
  );
}
