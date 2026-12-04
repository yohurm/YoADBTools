/**
 * YoColRow —— 表头行列轨道。
 * 缺省继承父级 YoColFrame 的 `--yohu-col-tracks`；传入 template 则覆盖。
 */
import type { JSX } from "solid-js";
import "./ColRow.css";
import { presenceAttr } from "../dom/flag";

export interface YoColRowProps {
  /** 缺省吃 `--yohu-col-tracks`。仅在没有 YoColFrame 时传入。 */
  template?: string;
  resizing?: boolean;
  class?: string;
  style?: JSX.CSSProperties;
  /** 供调用方直写行内变量（表头横滑），不改布局。 */
  elementRef?: (el: HTMLDivElement) => void;
  children: JSX.Element;
}

/**
 * 渲染表头一行。模块把列格（YoColHeader）作为 children。
 */
export function YoColRow(props: YoColRowProps): JSX.Element {
  return (
    <div
      class={`yohu-col-row${props.class ? ` ${props.class}` : ""}`}
      data-resizing={presenceAttr(props.resizing)}
      role="row"
      ref={(el) => props.elementRef?.(el)}
      style={{
        ...(props.template ? { "grid-template-columns": props.template } : {}),
        ...props.style,
      }}
    >
      {props.children}
    </div>
  );
}
