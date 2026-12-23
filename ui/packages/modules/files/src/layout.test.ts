import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { Density, controlRowHeight, setDensity } from "@yohu/ui";

function loadFilesCss(): string {
  const candidates = [
    resolve(process.cwd(), "src/files.css"),
    resolve(process.cwd(), "packages/modules/files/src/files.css"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const filesCss = loadFilesCss();

describe("文件表头布局契约", () => {
  it("列架盒子归 YoColFrame，模块不改它的伸缩和高度", () => {
    const table = [
      resolve(process.cwd(), "src/FileTable.tsx"),
      resolve(process.cwd(), "packages/modules/files/src/FileTable.tsx"),
    ]
      .map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : ""))
      .find(Boolean) ?? "";
    expect(table).not.toContain('class="yohu-files__table"');
    expect(filesCss).not.toContain(".yohu-files__table {");
    expect(filesCss).toContain(".yohu-files__table-list");
    expect(table).toContain('role="region"');
    expect(table).toContain('aria-label="文件列表操作区"');
    expect(table).toContain("getItemAriaLabel={(entry) => entry.name}");
    expect(table).toContain('class="yohu-files__cols--head"');
    expect(table).not.toContain("yohu-files__cols yohu-files__cols--head");
    expect(filesCss).not.toMatch(/\.yohu-files__cols--head\s*\{[^}]*height:/);
    expect(filesCss).not.toMatch(/\.yohu-files__cols--head\s*\{[^}]*flex-shrink:/);
    expect(filesCss).not.toMatch(/\.yohu-files__cols--head\s*\{[^}]*align-items:/);
  });

  it("清单行不承担左右 padding，避免把首列悬浮片推离左缘", () => {
    expect(filesCss).toMatch(/\.yohu-files__cols\s*\{[^}]*padding:\s*0/);
    expect(filesCss).not.toMatch(/\.yohu-files__cols\s*\{[^}]*padding:[^;}]*space-/);
  });

  it("表头与名称列垫交给 YoColCell，模块不自绘排序钮", () => {
    expect(filesCss).not.toContain("--yohu-col-header-content-pad:");
    expect(filesCss).not.toContain("--yohu-col-cell-pad");
    expect(filesCss).not.toContain("yohu-col-header");
    expect(filesCss).not.toContain(".yohu-files__sort");
    const tableCandidates = [
      resolve(process.cwd(), "src/FileTable.tsx"),
      resolve(process.cwd(), "packages/modules/files/src/FileTable.tsx"),
    ];
    const table =
      tableCandidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ??
      "";
    expect(table).not.toContain("yohu-virtual-list__row");
    expect(table).not.toContain("yohu-col-header__label");
    expect(table).toContain("controlRowHeight()");
    expect(table).not.toContain("FILE_ROW_HEIGHT");
    expect(table).toContain("Layout.IconSm");
    expect(table).not.toMatch(/size=\{16\}/);
    expect(filesCss).not.toMatch(/\.yohu-files__name\s*\{[^}]*padding-left/);
  });

  it("地址铬 hug，盒外不是路径栏", () => {
    const path = filesCss.match(/\.yohu-files__path\s*\{[^}]*\}/)?.[0] ?? "";
    expect(path).toContain("width: 100%");
    expect(path).toContain("cursor: default");
    expect(filesCss).not.toContain(".yohu-files__slot");
    expect(filesCss).not.toContain(".yohu-files__field");
    expect(filesCss).not.toContain(".yohu-files__crumb");
  });

  it("路径行只留上级与槽位，地址铬在 YoAddressField", () => {
    expect(filesCss).not.toContain("[data-leave");
    expect(filesCss).not.toContain("effects-exit");
    expect(filesCss).not.toContain(".yohu-files__address");
    expect(filesCss).not.toContain(".yohu-files__editor-clip");
    expect(filesCss).not.toContain(".yohu-files__vacant");
    expect(filesCss).not.toContain(".yohu-presence");
    expect(filesCss).not.toContain("100cqi");
    expect(filesCss).not.toContain("container-type");
    expect(filesCss).not.toContain(".yohu-text-field");
    expect(filesCss).not.toContain(".yohu-address");
    expect(filesCss).not.toContain("data-address");
    const slotCandidates = [
      resolve(process.cwd(), "src/AddressSlot.tsx"),
      resolve(process.cwd(), "packages/modules/files/src/AddressSlot.tsx"),
    ];
    const slot =
      slotCandidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ?? "";
    expect(slot).toContain('class="yohu-files__up"');
    expect(slot).not.toContain("data-address");
  });

  it("拖入高亮走 YoPanel edge + VirtualList hotKey，模块不写行铬", () => {
    const tableCandidates = [
      resolve(process.cwd(), "src/FileTable.tsx"),
      resolve(process.cwd(), "packages/modules/files/src/FileTable.tsx"),
    ];
    const table =
      tableCandidates.map((path) => (existsSync(path) ? readFileSync(path, "utf-8") : "")).find(Boolean) ??
      "";
    expect(table).toContain("hotKey");
    expect(table).not.toContain("FileTableBind");
    expect(table).not.toContain("yohu-files__row--drop");
    expect(filesCss).not.toContain(".yohu-files__row--drop");
    expect(filesCss).not.toMatch(/\.yohu-files__row\s*\{[^}]*height:/);
    expect(filesCss).not.toMatch(/\.yohu-files__row\s*\{[^}]*user-select:/);
    expect(filesCss).not.toContain("yohu-files__explorer-pane--drop");
    expect(filesCss).not.toContain("--yohu-corner-edge");
    expect(filesCss).not.toMatch(/\.yohu-files__explorer--drop\s*\{[^}]*outline:/);
    expect(filesCss).not.toContain(".yohu-empty-state");
    expect(filesCss).not.toContain(".yohu-loading");
    expect(filesCss).not.toContain(".yohu-panel");
    expect(filesCss).not.toContain(".yohu-panel__body");
    expect(filesCss).not.toContain(".yohu-dialog__body");
    expect(filesCss).not.toContain(":has(");
    expect(filesCss).not.toContain("__content");
    expect(filesCss).not.toContain("__scroller");
  });
});

describe("文件清单行高", () => {
  it("跟密度入口的控件高，模块不再自备一份", () => {
    const copies = [
      resolve(process.cwd(), "src/layout.ts"),
      resolve(process.cwd(), "packages/modules/files/src/layout.ts"),
    ];
    expect(copies.some((path) => existsSync(path))).toBe(false);
    setDensity("compact");
    expect(controlRowHeight()).toBe(Density.Compact.controlHeight);
    setDensity("comfortable");
    expect(controlRowHeight()).toBe(Density.Comfortable.controlHeight);
  });
});

function loadAddressSlot(): string {
  const candidates = [
    resolve(process.cwd(), "src/AddressSlot.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/AddressSlot.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

describe("地址槽接线", () => {
  it("只挂 YoAddressField，不自造输入", () => {
    const slot = loadAddressSlot();
    expect(slot).toContain("YoAddressField");
    expect(slot).not.toContain("<input");
    expect(slot).not.toContain("./address-edit");
    expect(slot).not.toContain("addressClickKind");
    expect(slot).not.toContain("addressDismissOutside");
    expect(slot).not.toContain("addressOpenCaret");
  });
});

function loadTransferToasts(): string {
  const candidates = [
    resolve(process.cwd(), "src/TransferToasts.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/TransferToasts.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const transferToasts = loadTransferToasts();

describe("传输 toast 契约", () => {
  it("作业同步进 YoToaster，不自绘坞", () => {
    expect(transferToasts).toContain("toaster.show");
    expect(transferToasts).toContain("toaster.update");
    expect(transferToasts).toContain("transferStore.dismiss");
    expect(transferToasts).toContain("sticky: true");
    expect(transferToasts).not.toContain("TransferDock");
    expect(transferToasts).not.toContain("YoCollapse");
    expect(transferToasts).not.toContain("YoProgressBar");
    expect(transferToasts).not.toContain("toggleTransfers");
  });

  it("模块 CSS 不自写 animation / 原生 overflow auto，也不再铺传输坞", () => {
    expect(filesCss).not.toMatch(/animation\s*:/);
    expect(filesCss).not.toMatch(/overflow:\s*auto/);
    expect(filesCss).not.toMatch(/overflow-y:\s*auto/);
    expect(filesCss).not.toMatch(/overflow:\s*scroll/);
    expect(filesCss).not.toMatch(/overflow-y:\s*scroll/);
    expect(filesCss).not.toContain(".yohu-files__transfer-bar");
    expect(filesCss).not.toContain(".yohu-files__transfer-slot");
    expect(filesCss).not.toContain(".yohu-files__transfer-viewport");
    expect(filesCss).not.toContain(".yohu-files__transfer-chrome");
  });
});

function loadPreviewFile(name: string): string {
  const candidates = [
    resolve(process.cwd(), `src/preview/${name}`),
    resolve(process.cwd(), `packages/modules/files/src/preview/${name}`),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const previewPane = `${loadPreviewFile("PreviewPane.tsx")}\n${loadPreviewFile("PreviewBody.tsx")}`;
const previewDialog = loadPreviewFile("PreviewDialog.tsx");

describe("预览图标尺寸", () => {
  it("只消费 Layout.IconPreview，不写死 48", () => {
    expect(previewPane).toContain("Layout.IconPreview");
    expect(previewPane).not.toMatch(/size=\{48\}/);
    expect(previewPane).toContain('overflow="hidden"');
    expect(previewPane).toContain("YoEmptyState");
    expect(previewPane).toContain("YoScroller");
    expect(previewPane).not.toContain("yohu-files__preview-scroll");
    expect(filesCss).not.toContain(".yohu-files__preview-scroll");
    expect(filesCss).not.toMatch(/\.yohu-files__preview\s*\{[^}]*height:/);
    expect(filesCss).not.toMatch(/\.yohu-files__preview\s*\{[^}]*min-height:/);
    expect(previewPane).toContain("YoDescriptionList");
    expect(previewPane).not.toContain("<dl");
    expect(previewPane).not.toContain("yohu-files__preview-empty");
    expect(previewPane).not.toContain("overflowX");
    expect(filesCss).not.toContain(".yohu-files__preview-empty");
    expect(filesCss).not.toContain(".yohu-files__preview-meta");
    expect(filesCss).not.toContain(".yohu-scroller");
    expect(filesCss).not.toContain(".yohu-scroller__view");
  });
});

function loadFileView(): string {
  const candidates = [
    resolve(process.cwd(), "src/FileView.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/FileView.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const fileView = loadFileView();

describe("页眉按钮样式", () => {
  it("预览是页眉次要，走 normal+neutral，不是 TEXTUAL", () => {
    const start = fileView.indexOf("<YoChrome");
    const chrome = fileView.slice(start, fileView.indexOf("<div", start));
    expect(chrome).toContain('buttonStyle="normal" tone="neutral"');
    expect(chrome).not.toContain('buttonStyle="textual"');
    expect(chrome).toContain("togglePreview");
    expect(chrome).toContain("previewToggleLabel");
    expect(fileView).not.toContain("收起预览");
    expect(previewPane).toContain("PREVIEW_TITLE");
    expect(previewPane).toContain("PREVIEW_COLLAPSE");
    expect(previewPane).not.toContain('title="收起预览"');
    expect(previewPane).toContain("previewEntryTypeLabel");
    expect(previewPane).toContain("previewEntrySizeText");
    expect(previewPane).toContain('term: "修改时间"');
  });
});

function loadDrop(): string {
  const candidates = [
    resolve(process.cwd(), "src/drop.ts"),
    resolve(process.cwd(), "packages/modules/files/src/drop.ts"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const dropSrc = loadDrop();

function loadDropSession(): string {
  const candidates = [
    resolve(process.cwd(), "src/drop-session.ts"),
    resolve(process.cwd(), "packages/modules/files/src/drop-session.ts"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const dropSessionSrc = loadDropSession();

describe("预览栏折叠", () => {
  it("由 YoSplitView 统一管理预览主次窗格", () => {
    expect(fileView).toContain("YoSplitView");
    expect(fileView).toContain("createFileLayoutStore");
    expect(fileView).not.toContain("YoCollapse");
    expect(fileView).not.toContain("yohu-recipe-preview");
    expect(fileView).not.toContain("yohu-recipe-rail");
    expect(fileView).not.toContain("preview-collapsed");
    // inert / aria-hidden 由 Collapse 的 __inner 管，模块不再手接。
    expect(fileView).not.toContain("closedAttr");
    // 时长曲线归 L1/L3：files.css 一条 transition 都不写。
    expect(filesCss).not.toContain("transition");
    expect(filesCss).not.toContain("yohu-files__stage");
  });

  it("拖动分隔线调整预览栏宽度", () => {
    expect(fileView).toContain("YoSplitView");
    expect(fileView).toContain('label="调节预览栏宽度"');
    expect(fileView).toContain("setPreviewWidth");
    expect(fileView).toContain("previewWidth");
    expect(filesCss).not.toContain(".yohu-files__preview-resizer");
    expect(fileView).toContain("FILE_PREVIEW_MAX_WIDTH");
    expect(fileView).toContain("yohu-files__preview-dock");
    expect(filesCss).toMatch(
      /\.yohu-files__preview-dock\s*\{[^}]*width:\s*100%/,
    );
    expect(filesCss).toMatch(/\.yohu-files__preview-dock\s*\{[^}]*height:\s*100%/);
    // 面板自己不再锁宽，否则会跟 YoPanel pane 变体的 flex 抢位。
    expect(filesCss).not.toMatch(/\.yohu-files__preview\s*\{/);
  });
});

describe("官方拖放契约", () => {
  it("api 形状进 dest；换算不读 globalThis", () => {
    expect(dropSrc).toContain("NativeDragDropEvent");
    expect(dropSrc).toContain("cssPointFromPhysical");
    expect(dropSrc).toContain("destDirFromEntries");
    expect(dropSrc).not.toContain("DropDragEvent");
    expect(dropSrc).not.toContain("devicePixelRatio");
    expect(dropSrc).not.toContain("globalThis");
    expect(dropSrc).not.toContain("files.dropIn");
    expect(dropSrc).not.toContain("readFolderTargets");
    expect(dropSrc).not.toContain("destDirName(");
    expect(fileView).toContain("createDropSession");
    expect(fileView).toContain("listRef");
    expect(fileView).toContain("listOffset");
    expect(fileView).toContain("onOffset");
    expect(fileView).not.toContain("onNativeDragDrop");
    expect(fileView).not.toContain("destDirFromEntries");
    expect(fileView).not.toContain("dropCommit");
    expect(fileView).not.toContain("devicePixelRatio");
    expect(fileView).not.toContain("dropSessionForEvent");
    expect(fileView).not.toContain("readFolderTargets");
    expect(fileView).not.toContain('querySelector(".yohu-virtual-list")');
    expect(fileView).not.toContain("files.dropIn");
    expect(fileView).not.toContain("ondrop=");
    expect(fileView).toContain("edge={panelHotEdge(dropHot())}");
    const dropEdge = '? "drop" : undefined';
    const filesRoot = dirname(fileURLToPath(import.meta.url));
    const dropEdgeOffenders = filesModuleSources(filesRoot).filter((file) => {
      let text = readFileSync(file, "utf8");
      if (file.includes(".test.")) text = text.replaceAll(dropEdge, "");
      return text.includes(dropEdge);
    });
    expect(dropEdgeOffenders).toEqual([]);
    expect(fileView).not.toContain("explorer-pane--drop");
    expect(fileView).not.toContain("yohu-files__explorer-pane");
    expect(fileView).not.toContain("deviceLabel");
    expect(fileView).toContain("selectedLabel");
    expect(fileView).not.toContain("overflowX");
  });

  it("松手 dest 与热态同一套清单下标，接线在 drop 层", () => {
    expect(dropSrc).toContain("dropCommit");
    expect(dropSrc).toContain("destDirFromEntries(css.x, css.y, ctx.space, ctx.entries)");
    expect(dropSessionSrc).toContain("host.listOffset()");
    expect(dropSrc).not.toContain("list.scrollTop");
    expect(dropSessionSrc).toContain("dropCommit");
    expect(dropSessionSrc).toContain("hostPixelRatio()");
    expect(dropSessionSrc).not.toContain("window.devicePixelRatio");
    expect(dropSessionSrc).toContain("requestAnimationFrame");
    expect(dropSessionSrc).toContain("bindNativeDragDrop");
    expect(dropSessionSrc).toContain("NATIVE_DRAG_SUBSCRIBE_FAILED");
    expect(dropSessionSrc).not.toContain("订阅官方拖放失败");
    expect(dropSessionSrc).toContain("event.position");
    expect(dropSessionSrc).not.toContain("readFolderTargets");
    expect(dropSessionSrc).not.toContain("destDirName(");
    expect(dropSessionSrc).not.toContain("event.x");
    expect(fileView).not.toContain("destDirName(");
    expect(fileView).not.toContain("event.position");
    expect(fileView).not.toContain("event.x");
    expect(fileView).not.toContain("resolveDropAt");
    expect(fileView).not.toContain("applyDropEvent");
    expect(fileView).not.toContain("elementFromPoint");
  });
});

function loadDeleteTargets(): string {
  const candidates = [
    resolve(process.cwd(), "src/DeleteTargets.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/DeleteTargets.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const deleteTargets = loadDeleteTargets();

function loadDeleteDialog(): string {
  const candidates = [
    resolve(process.cwd(), "src/DeleteDialog.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/DeleteDialog.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

function loadCreateDialog(): string {
  const candidates = [
    resolve(process.cwd(), "src/CreateDialog.tsx"),
    resolve(process.cwd(), "packages/modules/files/src/CreateDialog.tsx"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return readFileSync(candidate, "utf-8");
    }
  }
  return "";
}

const deleteDialog = loadDeleteDialog();
const createDialog = loadCreateDialog();

describe("确认删除多文件契约", () => {
  it("弹窗走 Dialog lead/main/tail，不把文件名拼成一段", () => {
    expect(fileView).toContain("DeleteDialog");
    expect(fileView).toContain("CreateDialog");
    expect(fileView).not.toContain("DeleteConfirm");
    expect(fileView).not.toContain("DeleteTargetList");
    expect(fileView).not.toContain("DeleteExpand");
    expect(deleteDialog).toContain("DeleteConfirm");
    expect(deleteDialog).toContain("DeleteTargetList");
    expect(deleteDialog).toContain("DeleteExpand");
    expect(deleteDialog).toContain("YoScroller");
    expect(deleteDialog).toContain("bodyLead");
    expect(deleteDialog).toContain("bodyTail");
    expect(deleteDialog).not.toContain('bodyOverflow="hidden"');
    expect(deleteDialog).toContain('initial="footer"');
    expect(deleteDialog).not.toContain('join("、")');
    const deleteFooter = deleteDialog.slice(deleteDialog.indexOf("确认删除"));
    expect(deleteFooter).toMatch(/<YoScroller[\s>]/);
    expect(deleteFooter).toContain('buttonStyle="normal"');
    expect(deleteFooter).toContain('tone="accent"');
    expect(deleteFooter).toContain('tone="danger"');
    expect(deleteFooter).not.toContain('tone="neutral"');
    expect(createDialog).toMatch(/<YoScroller[\s>]/);
    expect(createDialog).toContain("YoTextField");
    expect(createDialog).toContain("YoCorner");
    expect(createDialog).toContain("createReady");
    expect(fileView).toContain("TransferToasts");
    expect(fileView).not.toContain("TransferDock");
    expect(fileView).not.toContain("TransferPanel");
    expect(fileView).toContain('overflow="hidden"');
    expect(fileView).toContain("attachView");
    expect(fileView).not.toContain("pointInElement");
    expect(fileView).not.toContain("files.dropIn");
    expect(fileView).not.toContain("ondrop=");
    expect(fileView).not.toContain("DataTransfer.files");
    expect(fileView).toContain("dropHot");
    expect(fileView).toContain("onCleanup(() => toaster.destroy())");
    expect(fileView).not.toContain("Toast.success");
  });

  it("open 独立于名单，出场后再清载荷", () => {
    expect(deleteDialog).toContain("deleteOpen");
    expect(deleteDialog).toContain("onExitComplete");
    expect(deleteDialog).toContain("finishDelete");
    expect(deleteDialog).toContain("open={deleteOpen}");
    expect(deleteDialog).not.toContain("open={() => deleteNames().length");
    const closeBlock = deleteDialog.slice(deleteDialog.indexOf("const closeDelete"), deleteDialog.indexOf("const finishDelete"));
    expect(closeBlock).toContain("setDeleteOpen(false)");
    expect(closeBlock).not.toContain("setDeleteNames");
    expect(closeBlock).not.toContain("setDeleteExpanded");
  });

  it("新建窗 open 独立于 kind，出场后再清载荷", () => {
    expect(createDialog).toContain("createOpen");
    expect(createDialog).toContain("finishCreate");
    expect(createDialog).toContain("open={createOpen}");
    expect(createDialog).not.toContain("open={() => createKind() !== null}");
    expect(createDialog).toContain("createKindTitle");
    expect(createDialog).toContain("createKindSeed");
    expect(createDialog).toContain("createKindFieldLabel");
    expect(createDialog).toContain('fileColumnHeader("name")');
    expect(createDialog).not.toContain('label="名称"');
    expect(createDialog).not.toContain('title={createKind() === "dir" ? "新建目录" : "新建文件"}');
    expect(createDialog).not.toContain('ariaLabel={createKind() === "dir" ? "新目录名" : "新文件名"}');
    const closeBlock = createDialog.slice(createDialog.indexOf("const closeCreate"), createDialog.indexOf("const finishCreate"));
    expect(closeBlock).toContain("setCreateOpen(false)");
    expect(closeBlock).not.toContain("setCreateKind");
    expect(closeBlock).not.toContain("setCreateName");
    expect(closeBlock).not.toContain("setCreateError");
    const finishBlock = createDialog.slice(createDialog.indexOf("const finishCreate"), createDialog.indexOf("const openCreate"));
    expect(finishBlock).toContain("setCreateKind(null)");
    expect(finishBlock).toContain("setCreateName");
    expect(finishBlock).toContain("clearCreateError");
    const confirmBlock = createDialog.slice(createDialog.indexOf("const confirmCreate"), createDialog.indexOf("props.api"));
    expect(confirmBlock).toContain("closeCreate()");
    expect(confirmBlock).not.toContain("setCreateKind");
  });

  it("超出预览走一层 YoReveal", () => {
    expect(deleteTargets).toContain("YoReveal");
    expect(deleteTargets).not.toContain("YoCollapse");
    expect(deleteTargets).not.toContain('recipe="clip"');
    expect(deleteTargets).not.toContain('recipe="panel"');
    expect(deleteTargets.match(/<YoReveal /g)?.length).toBe(1);
  });

  it("芯片网格走 YoChip leading + dismiss，不自造关闭钮", () => {
    expect(filesCss).toMatch(
      /\.yohu-files__delete-grid\s*\{[^}]*grid-template-columns:\s*repeat\(auto-fit/,
    );
    expect(filesCss).toMatch(
      /\.yohu-files__delete-grid\s*\{[^}]*gap:\s*var\(--yohu-space-sm\)/,
    );
    expect(deleteTargets).toContain("yohu-files__delete-list");
    expect(deleteTargets).toContain("yohu-files__delete-rest");
    expect(deleteTargets).not.toContain("yohu-files__delete-more");
    expect(filesCss).toContain(".yohu-files__delete-list");
    expect(filesCss).toContain(".yohu-files__delete-rest");
    expect(filesCss).not.toContain("grid-column: 1 / -1");
    expect(filesCss).not.toContain("delete-more");
    expect(filesCss).not.toContain("delete-grid--rest");
    expect(deleteTargets).not.toContain("delete-grid--rest");
    expect(deleteTargets).toContain("YoChip");
    expect(deleteTargets).toContain("block");
    expect(deleteTargets).not.toContain("dismiss=");
    expect(deleteTargets).toContain("onDismiss");
    expect(deleteTargets).toContain("YoFileIcon");
    expect(deleteTargets).not.toContain("DismissMark");
    expect(deleteTargets).not.toContain("YoIconButton");
    expect(deleteTargets).not.toContain("yohu-recipe-dismiss");
    expect(deleteTargets).not.toContain("yohu-files__delete-chip-remove");
    expect(filesCss).not.toContain(".yohu-files__delete-chip-remove");
    expect(filesCss).not.toContain("yohu-recipe-dismiss");
    expect(filesCss).not.toContain("yohu-chip__remove");
    expect(deleteTargets).not.toContain("delete-scroller");
    expect(filesCss).not.toContain(".yohu-files__delete-scroller");
    expect(filesCss).not.toContain(".yohu-files__delete {");
    const deleteBlock = filesCss.slice(filesCss.indexOf(".yohu-files__confirm {"));
    expect(deleteBlock).not.toMatch(/overflow:\s*auto/);
    expect(deleteBlock).not.toMatch(/overflow-y:\s*auto/);
  });
});

/** 开着省略、关掉写成 true。先从测试源码剥掉针，再扫生产源码。 */
const CLOSED_TERNARY = "? true : undefined";

function filesModuleSources(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = resolve(dir, entry.name);
    if (entry.isDirectory()) out.push(...filesModuleSources(path));
    else if (entry.name.endsWith(".ts") || entry.name.endsWith(".tsx")) out.push(path);
  }
  return out;
}

describe("关掉写成 true", () => {
  it("生产源不手写开合省略", () => {
    const root = dirname(fileURLToPath(import.meta.url));
    const offenders = filesModuleSources(root).filter((file) => {
      let text = readFileSync(file, "utf8");
      if (file.includes(".test.")) text = text.replaceAll(CLOSED_TERNARY, "");
      return text.includes(CLOSED_TERNARY);
    });
    expect(offenders).toEqual([]);
  });
});

describe("新建草稿名裁空白只写一处", () => {
  it("create_draft_name_once", () => {
    const src = loadCreateDialog();
    expect(src.split("createName().trim()").length - 1).toBe(1);
  });
});

describe("磁盘幽灵", () => {
  it("address-edit / TransferPanel / TransferDock / store / progress 已不在磁盘", () => {
    const names = [
      "address-edit.ts",
      "address-edit.test.ts",
      "TransferPanel.tsx",
      "TransferPanel.test.tsx",
      "store.ts",
      "store.test.ts",
      "progress.ts",
      "progress.test.ts",
      "TransferDock.tsx",
      "TransferDock.test.tsx",
    ];
    for (const name of names) {
      const candidates = [
        resolve(process.cwd(), `src/${name}`),
        resolve(process.cwd(), `packages/modules/files/src/${name}`),
      ];
      expect(candidates.some((path) => existsSync(path)), name).toBe(false);
    }
  });
});

describe("投放提交走当前清单", () => {
  it("drop_uses_push_dest", () => {
    expect(fileView).not.toContain("pushLocals(paths, listingStore.session.path)");
    expect(fileView).toContain("pushLocals(paths)");
  });
});
