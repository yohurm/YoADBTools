/** 一个窗口只允许当前读取提交。自动追尾合并成一条待办，用户操作可以取代在途读取。 */
export type ReadKind = "replace" | "append" | "older" | "newer" | "tail";
type Read = (id: number, kind: ReadKind, current: () => boolean) => Promise<void>;
type Ticket = { kind: ReadKind; again: boolean; done: Promise<void> };

export function createReadQueue(read: Read) {
  const active = new Map<number, Ticket>();

  function request(id: number, kind: ReadKind): Promise<void> {
    const previous = active.get(id);
    if (previous) {
      if (kind === "append") {
        previous.again = true;
        return previous.done;
      }
      if ((kind === "older" || kind === "newer") &&
          (previous.kind === kind || previous.kind === "replace")) return previous.done;
    }

    const ticket: Ticket = { kind, again: false, done: Promise.resolve() };
    const current = () => active.get(id) === ticket;
    active.set(id, ticket);
    ticket.done = (async () => {
      try {
        do {
          ticket.again = false;
          await read(id, ticket.kind, current);
          ticket.kind = "append";
        } while (current() && ticket.again);
      } catch (error) {
        if (current()) throw error;
      } finally {
        if (current()) active.delete(id);
      }
    })();
    return ticket.done;
  }

  return {
    request,
    invalidate(id: number, automaticOnly = false) {
      const ticket = active.get(id);
      if (!ticket) return;
      ticket.again = false;
      if (!automaticOnly || ticket.kind === "append" || ticket.kind === "tail") active.delete(id);
    },
    dispose: () => active.clear(),
  };
}
