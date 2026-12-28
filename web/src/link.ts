// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The connection to the server: a stream of changes that comes back by itself.

export interface Listener {
  /** The server is there, or gone. */
  state(connected: boolean): void;
  /** The alarms have changed: ask for them. */
  alarms(): void;
}

/** Longest pause before the next try. */
const LONGEST = 15_000;

export class Link {
  private source: EventSource | undefined;
  private timer = 0;
  private pause = 500;
  private readonly listener: Listener;

  constructor(listener: Listener) {
    this.listener = listener;
  }

  open(): void {
    this.close();
    const source = new EventSource("/api/events?values=0");
    this.source = source;
    source.addEventListener("alarms", () => {
      this.pause = 500;
      this.listener.state(true);
      this.listener.alarms();
    });
    source.addEventListener("alarm", () => this.listener.alarms());
    source.addEventListener("error", () => {
      // the browser would try again by itself, but not after every kind of error
      this.close();
      this.listener.state(false);
      this.timer = window.setTimeout(() => this.open(), this.pause);
      this.pause = Math.min(this.pause * 2, LONGEST);
    });
  }

  private close(): void {
    window.clearTimeout(this.timer);
    this.source?.close();
  }
}
