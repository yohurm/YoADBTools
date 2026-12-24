import { Match, Show, Switch, createEffect, createSignal, type JSX } from "solid-js";

import { filesPreviewOpenExternal, previewAssetUrl, type PreviewDescriptor } from "@yohu/api";
import { YoButton } from "@yohu/ui";

import { CodePreview } from "./CodePreview";
import { previewKindLabel } from "./preview-model";
import { codeLanguageForName } from "./preview-code";

export interface PreviewContentProps {
  descriptor: PreviewDescriptor;
  onDownload?: () => void;
  onClear?: () => void;
}

export function PreviewContent(props: PreviewContentProps): JSX.Element {
  const [failed, setFailed] = createSignal(false);
  createEffect(() => {
    props.descriptor.id;
    setFailed(false);
  });
  const mediaUrl = () => props.descriptor.asset_path ? previewAssetUrl(props.descriptor.asset_path) : undefined;
  const media = () => props.descriptor.kind === "image" || props.descriptor.kind === "audio" || props.descriptor.kind === "video";
  const renderMedia = (): JSX.Element => (
    <Show when={!failed()} fallback={<div class="yohu-files__preview-fallback"><div class="yohu-files__preview-status">当前 WebView 无法解码此媒体，请使用系统打开或下载文件</div><Show when={props.onDownload}><YoButton buttonStyle="normal" tone="neutral" onClick={() => props.onDownload?.()}>下载文件</YoButton></Show></div>}>
      <Switch>
        <Match when={props.descriptor.kind === "image"}><img class="yohu-files__preview-image" src={mediaUrl()} alt="" onError={() => setFailed(true)} /></Match>
        <Match when={props.descriptor.kind === "audio"}><audio class="yohu-files__preview-audio" controls preload="metadata" src={mediaUrl()} onError={() => setFailed(true)} /></Match>
        <Match when={props.descriptor.kind === "video"}><video class="yohu-files__preview-video" controls preload="metadata" playsinline src={mediaUrl()} onError={() => setFailed(true)} /></Match>
      </Switch>
    </Show>
  );
  return (
    <div class="yohu-files__preview-rendered" data-preview-kind={props.descriptor.kind}>
      <Show when={media()}><div class="yohu-files__preview-kind">{previewKindLabel(props.descriptor.kind)}</div></Show>
      <Show when={media()}><div class="yohu-files__preview-actions"><YoButton buttonStyle="normal" tone="neutral" onClick={() => void filesPreviewOpenExternal(props.descriptor.id)}>用系统打开</YoButton><YoButton buttonStyle="normal" tone="neutral" onClick={() => props.onClear?.()}>清除缓存并重读</YoButton></div></Show>
      <Switch>
        <Match when={props.descriptor.kind === "text"}><CodePreview name={props.descriptor.name} source={props.descriptor.text ?? ""} format={props.descriptor.text_format} language={codeLanguageForName(props.descriptor.name)} /><Show when={props.descriptor.truncated}><div class="yohu-files__preview-status">内容已截取到预览上限</div></Show></Match>
        <Match when={media() && props.descriptor.asset_path}>{renderMedia()}</Match>
      </Switch>
    </div>
  );
}
