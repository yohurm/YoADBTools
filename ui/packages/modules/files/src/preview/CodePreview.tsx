import { createMemo, For, Show, type JSX } from "solid-js";
import type { PreviewTextFormat } from "@yohu/api";

import { CODE_HIGHLIGHT_LIMIT, highlightCode, highlightNodeClass } from "./preview-code";
import { createPreviewDocument } from "./preview-document";

type HighlightNode = NonNullable<ReturnType<typeof highlightCode>>[number];

export interface CodePreviewProps {
  name: string;
  source: string;
  format?: PreviewTextFormat;
  language?: string;
}

function renderNode(node: HighlightNode, key: string): JSX.Element | string {
  if (node.type === "text") return node.value;
  if (node.type !== "element") return "";
  return <span class={highlightNodeClass(node)} data-highlight-key={key}><For each={node.children as HighlightNode[]}>{(child, index) => renderNode(child, `${key}-${index()}`)}</For></span>;
}

function renderLine(line: string, language: string | undefined, key: string): JSX.Element {
  const nodes = language && line.length > 0 && line.length <= CODE_HIGHLIGHT_LIMIT ? highlightCode(line, language) : undefined;
  return <span class="yohu-files__code-line-text"><Show when={nodes} fallback={line || " "}>{(highlighted) => <For each={highlighted()}>{(node, index) => renderNode(node, `${key}-${index()}`)}</For>}</Show></span>;
}

export function CodePreview(props: CodePreviewProps): JSX.Element {
  const document = createMemo(() => createPreviewDocument(props.name, props.source, props.format, props.language));
  const large = createMemo(() => props.source.length > CODE_HIGHLIGHT_LIMIT && Boolean(props.language));
  return (
    <div class="yohu-files__code-preview" data-language={props.language ?? "plain"} data-line-count={document().lines.length}>
      <div class="yohu-files__code-surface" role="document" aria-label={`${props.name} 文本内容`}>
        <For each={document().lines}>{(line, index) => <div class="yohu-files__code-line"><span class="yohu-files__code-line-number" aria-hidden="true">{index() + 1}</span>{renderLine(line, large() ? undefined : props.language, `line-${index()}`)}</div>}</For>
      </div>
      <Show when={large()}><div class="yohu-files__preview-status">文件较大，已保留纯文本显示以保证页面响应</div></Show>
    </div>
  );
}
