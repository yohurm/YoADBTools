import { Show, Switch, Match, createEffect, createSignal, onCleanup } from "solid-js";

import { filesPreviewOpenExternal, previewAssetUrl, type PreviewDescriptor } from "@yohu/api";
import { YoButton, YoDescriptionList, YoEmptyState, YoFileIcon, YoIconButton, YoPanel, YoScroller } from "@yohu/ui";

import { entryOpensAsDir, entrySizeText, fileColumnHeader, fileTypeLabel, type ListingEntry, childPath } from "../model";
import { listingStore } from "../listing";
import { PREVIEW_COLLAPSE, PREVIEW_TITLE, previewEmptyDetail } from "../preview-label";
import { CodePreview } from "./CodePreview";
import { previewKindLabel, previewStore } from "./preview-store";

function selectedEntry(): ListingEntry | undefined {
  const list = listingStore.selectedEntries();
  return list.length === 1 ? list[0] : undefined;
}

export function PreviewPane(props: { onDownload?: () => void } = {}) {
  const [failedAssetId, setFailedAssetId] = createSignal<number>();

  createEffect(() => {
    const entry = selectedEntry();
    const serial = listingStore.serial();
    const generation = listingStore.generation();
    if (!listingStore.ui.previewOpen || !entry || !serial || !generation) {
      previewStore.reset();
      return;
    }
    const path = childPath(listingStore.session.path, entry.name);
    if (!path.ok) {
      previewStore.reset();
      return;
    }
    previewStore.select(entry, serial, generation, path.path);
  });

  onCleanup(() => previewStore.dispose());

  const renderAsset = (descriptor: PreviewDescriptor) => {
    const path = descriptor.asset_path;
    if (!path || (descriptor.kind !== "image" && descriptor.kind !== "audio" && descriptor.kind !== "video")) {
      return undefined;
    }
    const url = previewAssetUrl(path);
    return (
      <Show
        when={failedAssetId() !== descriptor.id}
        fallback={
          <div class="yohu-files__preview-actions">
            <div class="yohu-files__preview-status">当前 WebView 无法解码此媒体，请使用系统打开或下载文件</div>
            <Show when={props.onDownload}>
              <YoButton buttonStyle="normal" tone="neutral" onClick={() => props.onDownload?.()}>
                下载文件
              </YoButton>
            </Show>
          </div>
        }
      >
        <Switch>
          <Match when={descriptor.kind === "image"}>
            <img class="yohu-files__preview-image" src={url} alt="" onError={() => setFailedAssetId(descriptor.id)} />
          </Match>
          <Match when={descriptor.kind === "audio"}>
            <audio
              class="yohu-files__preview-audio"
              controls
              preload="metadata"
              src={url}
              onError={() => setFailedAssetId(descriptor.id)}
            />
          </Match>
          <Match when={descriptor.kind === "video"}>
            <video
              class="yohu-files__preview-video"
              controls
              preload="metadata"
              playsinline
              src={url}
              onError={() => setFailedAssetId(descriptor.id)}
            />
          </Match>
        </Switch>
      </Show>
    );
  };

  return (
    <YoPanel
      variant="pane"
      overflow="hidden"
      title={PREVIEW_TITLE}
      aria-label={PREVIEW_TITLE}
      actions={<YoIconButton icon="close" title={PREVIEW_COLLAPSE} onClick={() => listingStore.togglePreview()} />}
    >
      <YoScroller>
        <Show
          when={selectedEntry()}
          fallback={<YoEmptyState fill size="sm" icon="folder" title="选择一个项目以预览" />}
        >
          {(entry) => (
            <div class="yohu-files__preview-body">
              <YoFileIcon name={entry().name} folder={entryOpensAsDir(entry().kind)} size={32} />
              <div class="yohu-files__preview-name">{entry().name}</div>
              <YoDescriptionList
                items={[
                  { term: fileColumnHeader("type"), detail: fileTypeLabel(entry()) },
                  { term: fileColumnHeader("size"), detail: entrySizeText(entry().kind, entry().size, previewEmptyDetail()) },
                  { term: "修改时间", detail: entry().mtime || previewEmptyDetail() },
                  { term: "权限", detail: entry().permission },
                ]}
              />
              <div class="yohu-files__preview-content" aria-live="polite">
                <Switch>
                  <Match when={previewStore.state.status === "queued" || previewStore.state.status === "running"}>
                    <div class="yohu-files__preview-status">正在读取预览…</div>
                    <Show when={previewStore.state.progress?.total}>
                      {(total) => (
                        <progress
                          class="yohu-files__preview-progress"
                          max={total()}
                          value={previewStore.state.progress?.bytes ?? 0}
                        />
                      )}
                    </Show>
                  </Match>
                  <Match when={previewStore.state.status === "ready" && previewStore.state.descriptor}>
                    {(descriptor) => (
                      <div class="yohu-files__preview-rendered">
                        <div class="yohu-files__preview-kind">{previewKindLabel(descriptor().kind)}</div>
                        <Show when={descriptor().asset_path}>
                          {(_path) => (
                            <div class="yohu-files__preview-actions">
                              <YoButton
                                buttonStyle="normal"
                                tone="neutral"
                                onClick={() => void filesPreviewOpenExternal(descriptor().id)}
                              >
                                用系统打开
                              </YoButton>
                              <YoButton
                                buttonStyle="normal"
                                tone="neutral"
                                onClick={() => void previewStore.clearCache()}
                              >
                                清除缓存并重读
                              </YoButton>
                            </div>
                          )}
                        </Show>
                        <Switch>
                          <Match when={descriptor().kind === "text"}>
                            <CodePreview name={descriptor().name} source={descriptor().text ?? ""} />
                            <Show when={descriptor().truncated}>
                              <div class="yohu-files__preview-status">内容已截取到预览上限</div>
                            </Show>
                          </Match>
                          <Match when={descriptor().asset_path && (descriptor().kind === "image" || descriptor().kind === "audio" || descriptor().kind === "video")}>
                            {renderAsset(descriptor())}
                          </Match>
                        </Switch>
                      </div>
                    )}
                  </Match>
                  <Match when={previewStore.state.status === "unsupported" || previewStore.state.status === "failed" || previewStore.state.status === "cancelled"}>
                    <div class="yohu-files__preview-status">{previewStore.state.error || "当前文件暂时无法预览"}</div>
                  </Match>
                </Switch>
              </div>
            </div>
          )}
        </Show>
      </YoScroller>
    </YoPanel>
  );
}
