import { Show, createEffect, createMemo, createSignal, onCleanup, type JSX } from "solid-js";
import type { PreviewTextFormat } from "@yohu/api";

import { CODE_HIGHLIGHT_LIMIT, type HighlightRows } from "./preview-code";
import { createPreviewDocument, type PreviewDocument } from "./preview-document";
import { CodeViewport } from "./CodeViewport";
import "./CodePreview.css";

export interface CodePreviewProps {
  name: string;
  source: string;
  format?: PreviewTextFormat;
  language?: string;
}

/** 首帧直接可读。解析失败、超限或切换文件时不阻塞视口，也不复用旧文档的标记。 */
function CodeDocument(props: { name: string; doc: PreviewDocument }): JSX.Element {
  const [rows, setRows] = createSignal<HighlightRows>();
  const [plain, setPlain] = createSignal(false);
  const large = () => props.doc.source.length > CODE_HIGHLIGHT_LIMIT;
  createEffect(() => {
    const { language, source } = props.doc;
    if (!language || !source || large()) return;
    let worker: Worker | undefined;
    const stop = () => {
      worker?.terminate();
      worker = undefined;
    };
    onCleanup(stop);
    try {
      worker = new Worker(new URL("./preview-highlight.worker.ts", import.meta.url), { type: "module" });
      worker.onmessage = ({ data }: MessageEvent<HighlightRows | undefined>) => {
        setRows(data);
        setPlain(!data);
        stop();
      };
      worker.onerror = (event) => {
        event.preventDefault();
        setPlain(true);
        stop();
      };
      worker.postMessage({ source, language });
    } catch {
      stop();
      setPlain(true);
    }
  });

  return (
    <div class="yohu-files__code-preview" data-language={props.doc.language ?? "plain"} data-line-count={props.doc.lines.length}>
      <div class="yohu-files__code-caption">
        <span>{props.doc.language?.toUpperCase() ?? "文本"}</span>
        <span>{props.doc.lines.length} 行</span>
      </div>
      <div class="yohu-files__code-surface" role="document" aria-label={`${props.name} 文本内容`}>
        <CodeViewport lines={props.doc.lines} rows={rows()} formattedXml={props.doc.formattedXml} />
      </div>
      <Show when={props.doc.language && (large() || plain())}>
        <div class="yohu-files__preview-status">{large() ? "文件较大，已显示纯文本" : "当前语言高亮不可用，已显示纯文本"}</div>
      </Show>
    </div>
  );
}

export function CodePreview(props: CodePreviewProps): JSX.Element {
  const doc = createMemo(() => createPreviewDocument(props.name, props.source, props.format, props.language));
  return <Show when={doc()} keyed>{(value) => <CodeDocument name={props.name} doc={value} />}</Show>;
}
