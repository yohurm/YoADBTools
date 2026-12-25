import { highlightRows } from "./preview-highlight";
import type { HighlightRequest } from "./preview-code";

self.onmessage = ({ data }: MessageEvent<HighlightRequest>) => {
  self.postMessage(highlightRows(data.source, data.language));
};
