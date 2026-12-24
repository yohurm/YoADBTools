import { Show, type Accessor, type JSX } from "solid-js";

import { YoIconButton, YoPanel } from "@yohu/ui";

import { PREVIEW_COLLAPSE, PREVIEW_TITLE } from "../preview-label";
import { PreviewBody } from "./PreviewBody";
import type { PreviewContext } from "./preview-model";

export interface PreviewPaneProps {
  context: Accessor<PreviewContext | undefined>;
  onDownload?: () => void;
  onClose?: () => void;
  onExpand?: () => void;
}

/** 文件页右侧预览栏：自带 YoPanel 铬，内容体与弹窗共用 PreviewBody。 */
export function PreviewPane(props: PreviewPaneProps): JSX.Element {
  return (
    <div class="yohu-files__preview-pane">
      <YoPanel variant="pane" overflow="hidden" title={PREVIEW_TITLE} aria-label={PREVIEW_TITLE} actions={<>
        <Show when={props.onExpand}><YoIconButton icon="window-restore" title="弹窗预览" disabled={!props.context()} onClick={() => props.onExpand?.()} /></Show>
        <Show when={props.onClose}><YoIconButton icon="close" title={PREVIEW_COLLAPSE} onClick={() => props.onClose?.()} /></Show>
      </>}>
        <PreviewBody context={props.context} onDownload={props.onDownload} />
      </YoPanel>
    </div>
  );
}
