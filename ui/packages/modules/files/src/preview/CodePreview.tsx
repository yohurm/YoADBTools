import { createMemo, For, Show } from "solid-js";
import type { JSX } from "solid-js";

import {
  CODE_HIGHLIGHT_LIMIT,
  codeLanguageForName,
  highlightCode,
  highlightNodeClass,
} from "./preview-code";

type HighlightNode = NonNullable<ReturnType<typeof highlightCode>>[number];

export interface CodePreviewProps {
  name: string;
  source: string;
}

function renderNode(node: HighlightNode, key: string): JSX.Element | string {
  if (node.type === "text") return node.value;
  if (node.type !== "element") return "";
  const className = highlightNodeClass(node);
  return (
    <span class={className} data-highlight-key={key}>
      <For each={node.children as HighlightNode[]}>
        {(child, index) => renderNode(child, `${key}-${index()}`)}
      </For>
    </span>
  );
}

export function CodePreview(props: CodePreviewProps) {
  const language = createMemo(() => codeLanguageForName(props.name));
  const highlighted = createMemo(() => {
    const current = language();
    if (!current || props.source.length > CODE_HIGHLIGHT_LIMIT) return undefined;
    return highlightCode(props.source, current);
  });

  return (
    <div class="yohu-files__code-preview" data-language={language() ?? "plain"}>
      <Show
        when={highlighted()}
        fallback={
          <pre class="yohu-files__preview-text">{props.source}</pre>
        }
      >
        {(nodes) => (
          <pre class="yohu-files__preview-code">
            <For each={nodes()}>
              {(node, index) => renderNode(node, `root-${index()}`)}
            </For>
          </pre>
        )}
      </Show>
      <Show when={language() && props.source.length > CODE_HIGHLIGHT_LIMIT}>
        <div class="yohu-files__preview-status">文件较大，已保留纯文本显示以保证页面响应</div>
      </Show>
    </div>
  );
}
