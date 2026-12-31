# Phase 9 / 06 — A photo of the equipment

**Goal:** Whoever stands in the plant finds the right pump: the faceplate can show its photo (D-102).

**To do**
- `photo "photos/p1.jpg"` at an equipment or in a template; a file below the folder of the plant, PNG, JPEG or
  WebP by its first bytes, 2 MB at most. A missing or wrong file is a finding of `review`, not an error.
- Served under the id of the equipment, only to who may see the page, never by a path from the request;
  `img-src 'self'` for it alone.
- In the faceplate below the values and alarms, loaded when it is opened; a text for it in both languages;
  a click makes it larger. Without a photo nothing changes.
- Backup and `package` take the files along; the playground does without.

**Done when:** check.sh is clean; tests for `..`, links out of the folder, a wrong type, too large, and no
session; seen in the browser test in light and dark with a picture made by the test; push.

**Out of scope:** photos or logos on a process screen or the overview, upload in the page, cameras.
