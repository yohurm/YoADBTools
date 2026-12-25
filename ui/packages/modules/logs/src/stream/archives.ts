import { logFreeze, logRelease, matchesWireFilter, YoLog, type LogFilter } from "@yohu/api";
import type { ViewRow } from "../stack";

/** 窗口持有历史的生命周期。设备在归档前已消失时，保留同一份不可变的本地阅读页。 */
type Archive = {
  ready: Promise<number | null>;
  fallback: readonly ViewRow[];
};

export function createArchives() {
  const owned = new Map<number, Archive>();

  function retain(id: number, serial: string, fallback: readonly ViewRow[], stopped?: Promise<void>) {
    release(id);
    const freeze = () => logFreeze(serial);
    const ready = (stopped ? stopped.then(freeze, freeze) : freeze()).catch((error) => {
      YoLog.warn("logs", "历史快照不可用，保留当前阅读页", { error: String(error) });
      return null;
    });
    owned.set(id, { ready, fallback });
    return ready;
  }

  function release(id: number): void {
    const archive = owned.get(id);
    if (!archive) return;
    owned.delete(id);
    void archive.ready.then(async (key) => {
      if (key !== null) await logRelease(key);
    }).catch((error) => YoLog.warn("logs", "释放历史快照失败", { error: String(error) }));
  }

  return {
    retain,
    release,
    key: (id: number) => owned.get(id)?.ready,
    fallback: (id: number, filter: LogFilter) =>
      owned.get(id)?.fallback.filter((row) => matchesWireFilter(row.line, filter)),
    dispose: () => { for (const id of owned.keys()) release(id); },
  };
}
