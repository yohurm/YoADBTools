import { windowClose, type PreviewWindowRequest } from "@yohu/api";

import { PreviewPane } from "./PreviewPane";

/** 独立原生窗口只接收跨模块 DTO，不读取文件页或工作台 store。 */
export function PreviewWindow(props: { request: PreviewWindowRequest }) {
  return (
    <div class="yohu-files__preview-window">
      <PreviewPane
        context={() => props.request}
        onClose={() => void windowClose()}
      />
    </div>
  );
}
