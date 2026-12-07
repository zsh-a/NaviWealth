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
