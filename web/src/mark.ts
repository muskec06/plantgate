// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The shape of a priority, the same as in the drawings: nobody needs to tell colours apart.

import type { Alarm } from "./api.js";

const SHAPES: Record<Alarm["priority"], string> = {
  urgent: "M7 0L14 7L7 14L0 7Z",
  high: "M7 1L14 13H0Z",
  medium: "M1.5 1.5H12.5V12.5H1.5Z",
  low: "M1 7A6 6 0 1 0 13 7A6 6 0 1 0 1 7Z",
};

/** Filled while the alarm is on, an outline otherwise. It takes the colour of the text around it. */
export function mark(priority: Alarm["priority"], on: boolean): SVGSVGElement {
  const space = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(space, "svg");
  svg.setAttribute("viewBox", "-1 -1 16 16");
  svg.setAttribute("class", on ? "sign on" : "sign");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(space, "path");
  path.setAttribute("d", SHAPES[priority]);
  svg.append(path);
  return svg;
}
