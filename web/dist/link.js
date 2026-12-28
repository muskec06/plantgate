// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The connection to the server: a stream of changes that comes back by itself.
/** Longest pause before the next try. */
const LONGEST = 15_000;
export class Link {
    source;
    timer = 0;
    pause = 500;
    listener;
    constructor(listener) {
        this.listener = listener;
    }
    open() {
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
    close() {
        window.clearTimeout(this.timer);
        this.source?.close();
    }
}
