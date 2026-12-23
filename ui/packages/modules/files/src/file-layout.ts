import { createStore } from "solid-js/store";

export const FILE_PREVIEW_DEFAULT_WIDTH = 300;
export const FILE_PREVIEW_MIN_WIDTH = 240;
export const FILE_PREVIEW_MAX_WIDTH = 560;

export function clampFilePreviewWidth(width: number): number {
  if (!Number.isFinite(width)) return FILE_PREVIEW_DEFAULT_WIDTH;
  return Math.min(FILE_PREVIEW_MAX_WIDTH, Math.max(FILE_PREVIEW_MIN_WIDTH, Math.round(width)));
}

export function createFileLayoutStore() {
  const [state, setState] = createStore({
    previewOpen: false,
    previewWidth: FILE_PREVIEW_DEFAULT_WIDTH,
  });

  return {
    state,
    togglePreview(): void {
      setState("previewOpen", (open) => !open);
    },
    setPreviewWidth(width: number): void {
      setState("previewWidth", clampFilePreviewWidth(width));
    },
  };
}

export type FileLayoutStore = ReturnType<typeof createFileLayoutStore>;
