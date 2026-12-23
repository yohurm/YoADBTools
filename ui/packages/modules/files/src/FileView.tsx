/**
 * 文件管理 View：挂载、传 ref、接线 store。拖放会话与对话框自持状态。
 */

import { Show, createEffect, onCleanup, onMount, untrack } from "solid-js";

import { writeClipboard, clipboardFailureText, boundSerial, DEVICE_UNSELECTED, dialogFailureText, dialogOpenFile, dialogPickAccepted, dialogSaveFile, hostBaseName, ModuleTitle, openPreviewWindow, type DeviceSession, type DialogPick, type PreviewWindowRequest } from "@yohu/api";
import {
  YoBadge,
  YoButton,
  YoChrome,
  YoCollapse,
  YoPaneResizer,
  YoEmptyState,
  YoIconButton,
  YoPage,
  YoPanel,
  YoToaster,
  attachPanelKeys,
  closeContextMenu,
  createToaster,
  openContextMenu,
  panelHotEdge,
  type YoAddressFieldApi,
} from "@yohu/ui";

import { CreateDialog, type CreateDialogApi } from "./CreateDialog";
import { DeleteDialog, type DeleteDialogApi } from "./DeleteDialog";
import { FileTable } from "./FileTable";
import { PreviewPane } from "./PreviewPane";
import { RenameDialog, type RenameDialogApi } from "./RenameDialog";
import { TransferToasts } from "./TransferToasts";
import { createDropSession } from "./drop-session";
import {
  copyRemotePaths,
  filesKeyIsCut,
  filesKeyIsPaste,
  FILES_KEY_BINDINGS,
  FILES_LIST_SELECTOR,
  filesKeyIsCopy,
  filesKeyIsDelete,
  filesKeyIsEditPath,
  filesKeyIsGoUp,
  filesKeyIsOpen,
  filesKeyIsRefresh,
  filesKeyIsSelectAll,
  type FilesKeyAction,
} from "./keys";
import { filesListMenu } from "./menu";
import { previewToggleLabel } from "./preview-label";
import { PREVIEW_MAX_WIDTH, PREVIEW_MIN_WIDTH, childPath } from "./model";
import { AddressSlot } from "./AddressSlot";
import { listingStore } from "./listing";
import { transferStore } from "./transfers";
import { clipboardStore, copyNoteTone } from "./clipboard";
import "./files.css";

export function FileView(props: DeviceSession) {
  const toaster = createToaster();
  onCleanup(() => toaster.destroy());
  let pageEl: HTMLDivElement | undefined;
  let listEl: HTMLDivElement | undefined;
  let listOffset = 0;
  let addressSlot: YoAddressFieldApi | undefined;
  let deleteDialog: DeleteDialogApi | undefined;
  let createDialog: CreateDialogApi | undefined;
  let renameDialog: RenameDialogApi | undefined;

  const focusedSerial = (): string | null => boundSerial(props.selectedSerials);
  const singleListedFile = (): ReturnType<typeof listingStore.singleFile> => listingStore.singleFile();
  const singleListedEntry = (): ReturnType<typeof listingStore.singleEntry> => listingStore.singleEntry();
  const previewShown = (): boolean => listingStore.ui.previewOpen;
  const previewContext = (): PreviewWindowRequest | undefined => {
    const entry = singleListedEntry();
    const serial = listingStore.serial();
    const generation = listingStore.generation();
    if (!entry || !serial || !generation) return undefined;
    const path = childPath(listingStore.session.path, entry.name);
    if (path.ok === false) return undefined;
    return { serial, generation, path: path.path, entry };
  };
  const openPreviewPopup = (): void => {
    const context = previewContext();
    if (!context) return;
    void openPreviewWindow(context).catch((error) => {
      showFailure(String(error));
    });
  };
  const showFailure = (failure: string | undefined): void => {
    if (failure) toaster.show(failure, "error");
  };
  /**
   * 复制/剪切的提示。
   *
   * 目录树触顶**不是失败**：私有格式照写，应用内粘贴仍可用，只是拖到资源管理器
   * 会少条目。所以按「提示」而不是「错误」弹，避免用户以为复制没成。
   */
  const showCopyNote = (note: string | undefined): void => {
    if (!note) return;
    toaster.show(note, copyNoteTone(note));
  };
  const hostPathAbsent = (path: string | undefined): path is undefined | "" => !path;

  const drop = createDropSession({
    listEl: () => listEl,
    listOffset: () => listOffset,
    hasDevice: () => Boolean(focusedSerial()),
    blocked: () => Boolean(deleteDialog?.isOpen() || createDialog?.isOpen() || renameDialog?.isOpen()),
    intoFolder: () => props.settings.files_drop_into_folder,
    entries: () => listingStore.entries,
    onCommit: (paths, dirName) => {
      if (!dirName) {
        void transferStore.pushLocals(paths);
        return;
      }
      const dest = childPath(listingStore.session.path, dirName);
      if (!dest.ok) {
        listingStore.notifyError(dest.reason);
        return;
      }
      void transferStore.pushLocals(paths, dest.path);
    },
  });

  createEffect(() => {
    listingStore.bindSerial(focusedSerial());
  });

  createEffect(() => {
    const tick = listingStore.session.errorTick;
    const text = untrack(() => listingStore.session.error);
    if (tick > 0 && text) toaster.show(text, "error");
  });

  const dropHot = (): boolean => drop.session().hot;

  const dropDirName = (): string | null | undefined => {
    const session = drop.session();
    return session.hot ? session.dirName : undefined;
  };

  const hostPathFromPick = (pick: DialogPick): string | undefined => {
    const failure = dialogFailureText(pick);
    showFailure(failure);
    if (!dialogPickAccepted(pick)) return undefined;
    return pick.path;
  };

  const onUpload = async (): Promise<void> => {
    const path = hostPathFromPick(await dialogOpenFile({ title: "选择要上传的文件" }));
    if (hostPathAbsent(path)) return;
    const name = hostBaseName(path) || "upload.bin";
    void transferStore.push(path, name);
  };

  const onDownload = async (): Promise<void> => {
    const file = singleListedFile();
    if (!file) return;
    const path = hostPathFromPick(await dialogSaveFile({ defaultPath: file.name, title: "保存到本机" }));
    if (hostPathAbsent(path)) return;
    void transferStore.pull(file.name, path, file.size);
  };

  const startDownload = (): void => {
    void onDownload();
  };

  const copySelected = (): void => {
    const names = listingStore.selectionNames();
    if (names.length === 0) return;
    void clipboardStore.copy(names).then(showCopyNote);
  };

  const cutSelected = (): void => {
    const names = listingStore.selectionNames();
    if (names.length === 0) return;
    void clipboardStore.cut(names).then(showCopyNote);
  };

  const pasteInto = (): void => {
    void clipboardStore.paste().then((outcome) => showFailure(outcome.text));
  };

  /** 只写纯文本（老习惯）：每行一条设备绝对路径。 */
  const copySelectedPath = (): void => {
    const names = listingStore.selectionNames();
    if (names.length === 0) return;
    const text = copyRemotePaths(listingStore.session.path, names);
    void writeClipboard(text).then((result) => {
      const failure = clipboardFailureText(result);
      showFailure(failure);
    });
  };

  const openSelected = (event: KeyboardEvent): void => {
    const names = listingStore.selectionNames();
    const focused =
      event.target instanceof Element ? event.target.closest<HTMLElement>("[data-key]")?.dataset.key : undefined;
    const name = names.length === 1 ? names[0] : names.length === 0 ? focused : undefined;
    if (!name) return;
    void listingStore.enterDirectory(name);
  };

  const askDeleteSelection = (): void => {
    deleteDialog?.ask([...listingStore.selectionNames()]);
  };

  const askRenameSelection = (): void => {
    const entry = singleListedEntry();
    if (entry) renameDialog?.ask(entry.name);
  };

  const refreshListing = (): void => {
    void listingStore.refresh();
  };

  const onKeyAction = (action: FilesKeyAction, event: KeyboardEvent): void => {
    if (filesKeyIsSelectAll(action)) {
      listingStore.selectAll();
      return;
    }
    if (filesKeyIsCopy(action)) {
      copySelected();
      return;
    }
    if (filesKeyIsCut(action)) {
      cutSelected();
      return;
    }
    if (filesKeyIsPaste(action)) {
      pasteInto();
      return;
    }
    if (filesKeyIsDelete(action)) {
      askDeleteSelection();
      return;
    }
    if (filesKeyIsRefresh(action)) {
      refreshListing();
      return;
    }
    if (filesKeyIsGoUp(action)) {
      void listingStore.goUp();
      return;
    }
    if (filesKeyIsEditPath(action)) {
      addressSlot?.open();
      return;
    }
    if (filesKeyIsOpen(action)) openSelected(event);
  };

  onMount(() => {
    listingStore.attachView();
    void clipboardStore.subscribe();
    onCleanup(() => {
      listingStore.detachView();
      clipboardStore.dispose();
    });
    if (!pageEl) return;
    const stopKeys = attachPanelKeys(pageEl, {
      listSelector: FILES_LIST_SELECTOR,
      bindings: FILES_KEY_BINDINGS,
      onAction: onKeyAction,
    });
    onCleanup(() => {
      stopKeys();
      closeContextMenu();
    });
  });

  const openListMenu = (x: number, y: number): void => {
    const selected = listingStore.selectionNames().length > 0;
    openContextMenu(filesListMenu, {
      x,
      y,
      ctx: {
        canDownload: singleListedFile() !== undefined,
        canDelete: selected,
        canCopy: selected,
        canRename: singleListedEntry() !== undefined,
        newFile: () => createDialog?.open("file"),
        newDir: () => createDialog?.open("dir"),
        download: startDownload,
        copy: copySelected,
        cut: cutSelected,
        paste: pasteInto,
        copyPath: copySelectedPath,
        rename: askRenameSelection,
        remove: () => askDeleteSelection(),
      },
    });
  };

  return (
    <YoPage class="yohu-files" ref={(el) => { pageEl = el; }}>
      <YoChrome
        title={ModuleTitle.Files}
        leading={props.selectedLabel ? <YoBadge text={props.selectedLabel} tone="neutral" /> : undefined}
        dropIgnore
        actions={[
          { key: "upload", node: <YoButton onClick={() => void onUpload()}>上传</YoButton> },
          {
            key: "download",
            node: (
              <YoButton buttonStyle="normal" tone="neutral" disabled={singleListedFile() === undefined} onClick={startDownload}>
                下载
              </YoButton>
            ),
          },
          {
            key: "refresh",
            node: (
              <YoIconButton
                icon="refresh"
                title="刷新"
                loading={listingStore.session.loading}
                onClick={() => refreshListing()}
              />
            ),
          },
          {
            key: "preview",
            node: (
              <YoButton
                buttonStyle="normal" tone="neutral"
                aria-expanded={previewShown()}
                onClick={() => listingStore.togglePreview()}
              >
                {previewToggleLabel(previewShown())}
              </YoButton>
            ),
          },
        ]}
      />

      <div
        class="yohu-files__stage"
        data-preview-open={previewShown() ? "true" : "false"}
        style={{ "--yohu-files-preview-width": `${listingStore.ui.previewWidth}px` }}
      >
        <div class="yohu-files__explorer" data-drop="files">
          <YoPanel
            variant="pane"
            overflow="hidden"
            role="ops"
            edge={panelHotEdge(dropHot())}
            header={<AddressSlot api={(slot) => { addressSlot = slot; }} />}
          >
            <Show
              when={focusedSerial()}
              fallback={<YoEmptyState fill icon="folder" title={DEVICE_UNSELECTED} description="请在左侧设备栏选择在线设备" />}
            >
              <FileTable
                dropDirName={dropDirName()}
                listRef={(el) => { listEl = el; }}
                onOffset={(block) => { listOffset = block; }}
                onContextMenu={openListMenu}
              />
            </Show>
          </YoPanel>
        </div>
        <Show when={previewShown()}>
          <div class="yohu-files__preview-resizer">
            <YoPaneResizer
              value={listingStore.ui.previewWidth}
              minWidth={PREVIEW_MIN_WIDTH}
              maxWidth={PREVIEW_MAX_WIDTH}
              label="调节预览栏宽度"
              side="end"
              onWidthChange={(width) => listingStore.setPreviewWidth(width)}
            />
          </div>
        </Show>
        <div class="yohu-files__preview-slot" data-drop="ignore">
          <YoCollapse open={previewShown()} axis="inline" recipe="panel" flex="hug">
            <div class="yohu-files__preview-dock">
              <PreviewPane
                context={previewContext}
                onDownload={startDownload}
                onClose={() => listingStore.togglePreview()}
                onOpenWindow={openPreviewPopup}
              />
            </div>
          </YoCollapse>
        </div>
      </div>
      <div data-drop="ignore">
        <DeleteDialog api={(api) => { deleteDialog = api; }} />
        <CreateDialog api={(api) => { createDialog = api; }} />
        <RenameDialog api={(api) => { renameDialog = api; }} />
      </div>
      <TransferToasts toaster={toaster} />
      <YoToaster toaster={toaster} />
    </YoPage>
  );
}
