/**
 * 生效徽章（设置页唯一措辞源）。
 *
 * 「立即生效」由分区标题统一承担（`ImmediateBadge`），行内只在**不是**立即生效时挂
 * `EffectBadge`——避免同一句话在每一行重复一遍。
 */

import type { JSX } from "solid-js";

import { YoBadge } from "@yohu/ui";

import { settingsStore } from "../stores";
import { immediateCopy } from "./settings-copy";

/** 非立即生效的时机。 */
export type DeferredEffect = "restart" | "nextCapture" | "nextStart";

function deferredText(kind: DeferredEffect): string {
  switch (kind) {
    case "restart":
      return "重启生效";
    case "nextCapture":
      return "下次采集生效";
    case "nextStart":
      return "下次启动生效";
  }
}

/** 分区标题上的「立即生效」：整区立即生效时只挂这一颗。 */
export function ImmediateBadge(): JSX.Element {
  return <YoBadge text={immediateCopy()} tone={settingsStore.accentTone()} />;
}

/** 行内徽章：只给延后生效的行挂。 */
export function EffectBadge(props: { kind: DeferredEffect }): JSX.Element {
  return <YoBadge text={deferredText(props.kind)} tone={settingsStore.neutralTone()} />;
}
