import { For, Show, createMemo, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import type { PreviewTextFormat } from "@yohu/api";
import { YoScroller } from "@yohu/ui";

import { CODE_HIGHLIGHT_LIMIT, highlightCode, highlightNodeClass } from "./preview-code";
import { createPreviewDocument } from "./preview-document";

type HighlightNode = NonNullable<ReturnType<typeof highlightCode>>[number];

const CODE_LINE_HEIGHT = 22;
const CODE_CHAR_WIDTH = 8;
const CODE_GUTTER_WIDTH = 72;
const CODE_OVERSCAN = 10;

export interface CodePreviewProps {
  name: string;
  source: string;
  format?: PreviewTextFormat;
  language?: string;
}

function renderNode(node: HighlightNode, key: string): JSX.Element | string {
  if (node.type === "text") return node.value;
  if (node.type !== "element") return "";
  return (
    <span class={highlightNodeClass(node)} data-highlight-key={key}>
      <For each={node.children as HighlightNode[]}>
        {(child, index) => renderNode(child, `${key}-${index()}`)}
      </For>
    </span>
  );
}

interface CodeLineProps {
  number: number;
  source: string;
  language?: string;
  highlight: boolean;
}

function CodeLine(props: CodeLineProps): JSX.Element {
  const nodes = createMemo(() => {
    if (!props.highlight || !props.language || props.source.length === 0 || props.source.length > CODE_HIGHLIGHT_LIMIT) {
      return undefined;
    }
    return highlightCode(props.source, props.language);
  });
  return (
    <div class="yohu-files__code-line" style={{ height: `${CODE_LINE_HEIGHT}px` }} data-line={props.number}>
      <span class="yohu-files__code-line-number" aria-hidden="true">{props.number}</span>
      <span class="yohu-files__code-line-text">
        <Show when={nodes()} fallback={props.source || " "}>
          {(highlighted) => (
            <For each={highlighted()}>
              {(node, index) => renderNode(node, `line-${props.number}-${index()}`)}
            </For>
          )}
        </Show>
      </span>
    </div>
  );
}

interface CodeViewportProps {
  lines: readonly string[];
  language?: string;
  highlight: boolean;
}

/**
 * CodeMirror/VS Code 同类的三层视图。
 * 文档层是不可变行数组，视口层只挂载可视行，滚动层只移动一个平面。
 * 代码预览保持 GitHub 常见的 no-wrap 规则，长行通过横向滚动查看。
 */
function CodeViewport(props: CodeViewportProps): JSX.Element {
  let view: HTMLDivElement | undefined;
  const [viewportHeight, setViewportHeight] = createSignal(0);
  const [blockOffset, setBlockOffset] = createSignal(0);
  const [inlineOffset, setInlineOffset] = createSignal(0);
  const maxLineLength = createMemo(() => props.lines.reduce((max, line) => Math.max(max, line.length), 0));
  const contentWidth = createMemo(() =>
    Math.max(CODE_GUTTER_WIDTH, maxLineLength() * CODE_CHAR_WIDTH + CODE_GUTTER_WIDTH),
  );
  const firstLine = createMemo(() =>
    Math.max(0, Math.floor(blockOffset() / CODE_LINE_HEIGHT) - CODE_OVERSCAN),
  );
  const visibleLines = createMemo(() => {
    const visibleCount = Math.max(1, Math.ceil(viewportHeight() / CODE_LINE_HEIGHT) + CODE_OVERSCAN * 2);
    const start = firstLine();
    return props.lines.slice(start, Math.min(props.lines.length, start + visibleCount)).map((source, index) => ({
      source,
      number: start + index + 1,
    }));
  });
  const measure = (): void => {
    if (view) setViewportHeight(view.clientHeight);
  };

  onMount(() => {
    measure();
    if (!view || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(view);
    onCleanup(() => observer.disconnect());
  });

  return (
    <YoScroller
      class="yohu-files__code-scroll"
      axis="both"
      extent={() => ({
        block: props.lines.length * CODE_LINE_HEIGHT,
        inline: contentWidth(),
      })}
      onOffset={(block, inline) => {
        setBlockOffset(block);
        setInlineOffset(inline);
      }}
      viewRef={(element) => {
        view = element;
        measure();
      }}
    >
      <div
        class="yohu-files__code-plane"
        style={{
          width: `${contentWidth()}px`,
          height: `${props.lines.length * CODE_LINE_HEIGHT}px`,
          transform: `translate3d(-${inlineOffset()}px, -${blockOffset()}px, 0)`,
        }}
      >
        <div class="yohu-files__code-window" style={{ top: `${firstLine() * CODE_LINE_HEIGHT}px`, width: `${contentWidth()}px` }}>
          <For each={visibleLines()}>
            {(line) => (
              <CodeLine
                number={line.number}
                source={line.source}
                language={props.language}
                highlight={props.highlight}
              />
            )}
          </For>
        </div>
      </div>
    </YoScroller>
  );
}

export function CodePreview(props: CodePreviewProps): JSX.Element {
  const document = createMemo(() => createPreviewDocument(props.name, props.source, props.format, props.language));
  const highlight = createMemo(() => props.source.length <= CODE_HIGHLIGHT_LIMIT && Boolean(props.language));
  return (
    <div class="yohu-files__code-preview" data-language={props.language ?? "plain"} data-line-count={document().lines.length}>
      <div class="yohu-files__code-surface" role="document" aria-label={`${props.name} 文本内容`}>
        <CodeViewport lines={document().lines} language={props.language} highlight={highlight()} />
      </div>
      <Show when={!highlight() && props.language}>
        <div class="yohu-files__preview-status">文件较大，已保留纯文本显示以保证页面响应</div>
      </Show>
    </div>
  );
}
