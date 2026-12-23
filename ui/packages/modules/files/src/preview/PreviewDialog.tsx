import type { Accessor, JSX } from "solid-js";

import { YoButton, YoDialog, YoScroller } from "@yohu/ui";

import { PREVIEW_TITLE } from "../preview-label";
import { PreviewBody } from "./PreviewBody";
import type { PreviewContext } from "./preview-model";

export interface PreviewDialogProps {
  open: Accessor<boolean>;
  context: Accessor<PreviewContext | undefined>;
  onClose: () => void;
  onDownload?: () => void;
}

/** 应用内弹窗预览：同窗口内的 YoDialog，不创建原生窗口，不共享文件列表 store。 */
export function PreviewDialog(props: PreviewDialogProps): JSX.Element {
  return (
    <YoDialog
      open={props.open}
      title={PREVIEW_TITLE}
      width={880}
      height={640}
      bodyPad="none"
      bodyOverflow="hidden"
      onClose={props.onClose}
      footer={<YoButton buttonStyle="normal" tone="accent" onClick={props.onClose}>关闭</YoButton>}
    >
      <div class="yohu-files__preview-dialog">
        <YoScroller>
          <PreviewBody context={props.context} onDownload={props.onDownload} />
        </YoScroller>
      </div>
    </YoDialog>
  );
}
