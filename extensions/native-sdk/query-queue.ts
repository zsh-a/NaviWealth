/** One running read, one replaceable pending read per mounted resource.
 *
 * Native work already dispatched can finish, but superseded work cannot
 * publish and intermediate requests never reach the host.
 */
export class LatestRead {
  private generation = 0;
  private running = false;
  private pending?: () => Promise<void>;

  submit<T>(read: () => Promise<T>, accept: (value: T) => void, reject: (error: unknown) => void) {
    const generation = ++this.generation;
    this.pending = async () => {
      try {
        const value = await read();
        if (generation === this.generation) {
          accept(value);
        }
      } catch (error) {
        if (generation === this.generation) {
          reject(error);
        }
      }
    };
    if (!this.running) {
      void this.drain();
    }
  }

  cancel() {
    this.generation++;
    this.pending = undefined;
  }

  private async drain() {
    this.running = true;
    // Coalesce synchronous signal edits before dispatching native work.
    await Promise.resolve();
    try {
      while (this.pending) {
        const next = this.pending;
        this.pending = undefined;
        await next();
      }
    } finally {
      this.running = false;
    }
  }
}

/** Resolve the same exact query/revision once, even across retained pages. */
export class QueryCache {
  private entries = new Map<string, { revision: string; result: Promise<unknown> }>();
  private capacity: number;

  constructor(capacity = 64) {
    this.capacity = capacity;
  }

  read<T>(key: string, revision: string, load: () => Promise<T>, force = false): Promise<T> {
    const previous = this.entries.get(key);
    if (!force && previous?.revision === revision) {
      this.entries.delete(key);
      this.entries.set(key, previous);
      return previous.result as Promise<T>;
    }
    const result = load();
    const entry = { revision, result };
    this.entries.delete(key);
    this.entries.set(key, entry);
    if (this.entries.size > this.capacity) {
      const oldest = this.entries.keys().next().value;
      if (oldest !== undefined) {
        this.entries.delete(oldest);
      }
    }
    void result.catch(() => {
      if (this.entries.get(key) === entry) {
        this.entries.delete(key);
      }
    });
    return result;
  }
}
