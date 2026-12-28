// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The connection to the server: a stream of changes that comes back by itself.

import { told } from "./text.js";

/** A group of a screen, ready to be put in place of the old one. */
export interface Part {
  id: string;
  svg: string;
}

export interface Listener {
  /** The server is there, or gone. */
  state(connected: boolean): void;
  /** The alarms have changed: ask for them. */
  alarms(): void;
  draw(parts: Part[]): void;
  /** Another plant runs now. */
  plant(): void;
}

/** Longest pause before the next try. */
const LONGEST = 15_000;
/** The server says something every ten seconds; after this long it is gone. */
const SILENCE = 25_000;

export class Link {
  private source: EventSource | undefined;
  private screen: string | undefined;
  private timer = 0;
  private watch = 0;
  private pause = 500;
  private readonly listener: Listener;

  constructor(listener: Listener) {
    this.listener = listener;
  }

  /** Follows the alarms, and a screen if there is one. */
  open(screen: string | undefined): void {
    this.screen = screen;
    this.close();
    const more = screen === undefined ? "" : `&screen=${encodeURIComponent(screen)}`;
    const source = new EventSource(told(`/api/events?values=0${more}`));
    this.source = source;
    const on = (name: string, act: (data: string) => void) =>
      source.addEventListener(name, (event: MessageEvent<string>) => {
        this.heard();
        act(event.data);
      });
    on("alarms", () => {
      this.pause = 500;
      this.listener.state(true);
      this.listener.alarms();
    });
    on("alarm", () => this.listener.alarms());
    on("draw", (data) => this.listener.draw((JSON.parse(data) as { parts: Part[] }).parts));
    on("alive", () => undefined);
    // the server ends the stream after it; the screen may be gone, so nothing asks for it again
    on("plant", () => {
      this.open(undefined);
      this.listener.plant();
    });
    // the browser would try again by itself, but not after every kind of error
    source.addEventListener("error", () => this.lost());
    this.heard();
  }

  /** Whether a screen is followed. */
  follows(): boolean {
    return this.screen !== undefined;
  }

  private heard(): void {
    window.clearTimeout(this.watch);
    this.watch = window.setTimeout(() => this.lost(), SILENCE);
  }

  private lost(): void {
    this.close();
    this.listener.state(false);
    // what comes back may be another plant; its views ask for their screen themselves
    this.timer = window.setTimeout(() => this.open(undefined), this.pause);
    this.pause = Math.min(this.pause * 2, LONGEST);
  }

  /** Until it is opened again. */
  stop(): void {
    this.close();
  }

  private close(): void {
    window.clearTimeout(this.timer);
    window.clearTimeout(this.watch);
    this.source?.close();
  }
}
