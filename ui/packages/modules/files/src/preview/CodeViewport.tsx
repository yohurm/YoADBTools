import { For, Show, createMemo, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { YoScroller } from "@yohu/ui";
import type { CodeToken, HighlightRows } from "./preview-code";

const LINE_HEIGHT = 22;
const OVERSCAN = 8;

function CodeLine(props: { source: string; tokens?: CodeToken[] }): JSX.Element {
  return (
    <span class="yohu-files__code-line-text">
      <Show when={props.tokens?.length} fallback={props.source}>
        <For each={props.tokens}>
          {(token, i) => {
            const start = i() ? props.tokens![i() - 1]!.end : 0;
            const text = props.source.slice(start, token.end);
            return token.className ? <span class={token.className}>{text}</span> : text;
          }}
        </For>
      </Show>
    </span>
  );
}

/** 行索引作为稳定的键。两个图层共用可见范围和纵向偏移，横向偏移只作用于正文。 */
export function CodeViewport(props: { lines: readonly string[]; rows?: HighlightRows; formattedXml?: boolean }): JSX.Element {
  let plane!: HTMLDivElement;
  let ruler!: HTMLSpanElement;
  let content!: HTMLDivElement;
  const [height, setHeight] = createSignal(0);
  const [width, setWidth] = createSignal(0);
  const [top, setTop] = createSignal(0);
  const [left, setLeft] = createSignal(0);
  const gutter = () => Math.max(3, String(props.lines.length).length) + 2;
  const longest = createMemo(() => props.lines.reduce((max, line) => Math.max(max, line.length), 0));
  const first = createMemo(() => Math.max(0, Math.floor(top() / LINE_HEIGHT) - OVERSCAN));
  const count = createMemo(() => Math.ceil(height() / LINE_HEIGHT) + 1 + OVERSCAN * 2);
  const visible = createMemo(() => {
    const start = first();
    const n = Math.min(props.lines.length - start, count());
    return Array.from({ length: n }, (_, i) => start + i);
  });
  const y = () => first() * LINE_HEIGHT - top();

  onMount(() => {
    let frame = 0;
    let widest = 0;
    let charWidth = 0;
    const measure = () => {
      frame = 0;
      // 用当前字体测量 ch。制表符、中文和组合字符以实际行宽补足滚动范围。
      const unit = ruler.offsetWidth / 100;
      if (charWidth !== unit) widest = 0;
      charWidth = unit;
      widest = Math.max(widest, content.offsetWidth, longest() * unit);
      setWidth(Math.ceil(widest + (gutter() + 2) * unit));
      setHeight(plane.clientHeight);
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      if (!frame) frame = requestAnimationFrame(measure);
    });
    for (const el of [plane, ruler, content]) observer.observe(el);
    onCleanup(() => {
      observer.disconnect();
      if (frame) cancelAnimationFrame(frame);
    });
  });

  return (
    <YoScroller
      class="yohu-files__code-scroll"
      axis="both"
      extent={() => ({ block: props.lines.length * LINE_HEIGHT, inline: width() })}
      viewRef={(el) => { el.tabIndex = 0; }}
      onOffset={(block, inline) => {
        setTop(block);
        setLeft(inline);
      }}
    >
      <div ref={plane} class="yohu-files__code-plane"
        style={{ "--code-gutter": `${gutter()}ch`, "--code-height": `${LINE_HEIGHT}px` }}>
        <span class="yohu-files__code-ruler" ref={ruler} aria-hidden="true" />
        <div ref={content} class="yohu-files__code-window"
          style={{ transform: `translate3d(${-left()}px, ${y()}px, 0)` }}>
          <For each={visible()}>
            {(index) => <div class="yohu-files__code-line" data-line={index + 1}
              style={props.formattedXml ? { "--xml-indent": props.lines[index]!.search(/\S/) } : undefined}>
              <CodeLine source={props.lines[index]!} tokens={props.rows?.[index]} />
            </div>}
          </For>
        </div>
        <div class="yohu-files__code-gutter" aria-hidden="true"
          style={{ transform: `translateY(${y()}px)` }}>
          <For each={visible()}>
            {(index) => <div class="yohu-files__code-line-number">{index + 1}</div>}
          </For>
        </div>
      </div>
    </YoScroller>
  );
}
