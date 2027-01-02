#!/usr/bin/env python3
# Copyright (C) 2026 Mustafa Keceli. All rights reserved.
# Proprietary: see LICENSE.
"""Makes the documents a folder of static pages, target/site: the guide (scripts/guide-test.py
does what it says), the language, the card, every code, and the playground. Nothing is published.
Fails when a link leads nowhere. Needs scripts/playground.sh first."""

import html
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "site"
PLAYGROUND = ROOT / "target" / "playground"

STYLE = """/* Copyright (C) 2026 Mustafa Keceli. All rights reserved.
   Proprietary: see LICENSE. */
:root { --bg: #f7f8f8; --ink: #22272b; --soft: #505960; --edge: #c4c9ce; --code: #e9ebed; --link: #123a66;
  color-scheme: light; font: 16px/1.55 system-ui, -apple-system, "Segoe UI", Roboto, Arial, sans-serif; }
@media (prefers-color-scheme: dark) {
  :root { --bg: #1b1f22; --ink: #e3e6e8; --soft: #a4adb5; --edge: #4a525a; --code: #282d31; --link: #a9cdf2; color-scheme: dark; }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--ink); display: grid; grid-template-columns: 15rem minmax(0, 48rem); gap: 2.5rem; padding: 1.5rem; }
a { color: var(--link); }
nav ul { list-style: none; margin: 0; padding: 0; }
nav li { margin: .3rem 0; }
nav b { display: block; margin: 0 0 .8rem; }
nav [aria-current] { font-weight: 600; text-decoration: none; color: inherit; }
h1 { font-size: 1.7rem; margin: 0 0 1rem; } main h1:not(:first-child) { margin-top: 2.5rem; }
h2 { font-size: 1.25rem; margin: 2rem 0 .6rem; } h3 { font-size: 1.05rem; }
code { font: .88em ui-monospace, "Cascadia Mono", Menlo, Consolas, monospace; background: var(--code); padding: .1em .3em; border-radius: 3px; overflow-wrap: anywhere; }
pre { background: var(--code); padding: .8rem 1rem; border-radius: 4px; overflow-x: auto; }
pre code { padding: 0; background: none; overflow-wrap: normal; } pre b { font-weight: 600; }
.file { color: var(--soft); font-size: .85rem; margin: 1rem 0 -.8rem; }
table { border-collapse: collapse; display: block; overflow-x: auto; }
th, td { text-align: left; vertical-align: top; border-bottom: 1px solid var(--edge); padding: .35rem .8rem .35rem 0; }
img { max-width: 100%; border: 1px solid var(--edge); border-radius: 4px; }
footer { color: var(--soft); font-size: .85rem; border-top: 1px solid var(--edge); margin-top: 3rem; padding-top: .6rem; }
@media (max-width: 50rem) { body { grid-template-columns: minmax(0, 1fr); gap: 1rem; } }
"""


def anchor(text):
    return re.sub(r"[^\w-]", "", re.sub(r"\s+", "-", re.sub(r"[`*]", "", text).strip().lower()))


def inline(text):
    """What stands inside of a line. Code is taken out first, so nothing in it is looked at."""
    kept = []

    def keep(markup):
        kept.append(markup)
        return f"\0{len(kept) - 1}\0"

    text = re.sub(r"``? ?(.+?) ?``?(?!`)", lambda m: keep(f"<code>{html.escape(m[1].replace(chr(92) + '|', '|'))}</code>"), text)
    text = html.escape(text, quote=False)
    text = re.sub(r"&lt;(https?://[^&\s]+)&gt;", lambda m: keep(f'<a href="{m[1]}">{m[1]}</a>'), text)
    text = re.sub(r"!\[([^]]*)\]\(([^)]+)\)", lambda m: f'<img src="{m[2]}" alt="{html.escape(m[1])}">', text)
    text = re.sub(r"\[([^]]+)\]\(([^)]+)\)", lambda m: f'<a href="{page_of(m[2])}">{m[1]}</a>', text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    while "\0" in text:
        text = re.sub(r"\0(\d+)\0", lambda m: kept[int(m[1])], text)
    return text


def page_of(link):
    """All pages are in one folder."""
    if link.startswith("http"):
        return link
    name, mark, place = link.partition("#")
    return re.sub(r"\.md$", ".html", name.rsplit("/", 1)[-1]).lower() + mark + place


def code(kind, name, lines):
    text = "\n".join(lines)
    if kind == "console":
        shown = [f"<b>{html.escape(l)}</b>" if l.startswith("$ ") else html.escape(l) for l in lines]
        text = "\n".join(shown)
    else:
        text = html.escape(text)
    title = f'<p class="file">{html.escape(name.lstrip("+"))}{", further on" if name.startswith("+") else ""}</p>\n' if name else ""
    return f'{title}<pre tabindex="0"><code>{text}</code></pre>'


def table(rows):
    cells = [[c.strip() for c in re.split(r"(?<!\\)\|", row.strip().strip("|"))] for row in rows]
    line = lambda tag, row: "<tr>" + "".join(f"<{tag}>{inline(c)}</{tag}>" for c in row) + "</tr>"
    return "<table><thead>" + line("th", cells[0]) + "</thead><tbody>" + "".join(line("td", r) for r in cells[2:]) + "</tbody></table>"


def markdown(text):
    """As much of Markdown as these documents use."""
    out, lines, i = [], text.splitlines(), 0
    while i < len(lines):
        line = lines[i]
        fence = re.match(r"```(\w*) ?(\S*)$", line)
        if fence:
            end = lines.index("```", i + 1)
            out.append(code(fence[1], fence[2], lines[i + 1:end]))
            i = end + 1
        elif not line.strip():
            i += 1
        elif heading := re.match(r"(#{1,4}) (.+)", line):
            level = len(heading[1])
            out.append(f'<h{level} id="{anchor(heading[2])}">{inline(heading[2])}</h{level}>')
            i += 1
        elif line.startswith("|"):
            end = next((n for n in range(i, len(lines)) if not lines[n].startswith("|")), len(lines))
            out.append(table(lines[i:end]))
            i = end
        elif line.startswith("- "):
            items = []
            while i < len(lines) and re.match(r"- |  +\S", lines[i]):
                if lines[i].startswith("- "):
                    items.append(lines[i][2:])
                else:
                    items[-1] += " " + lines[i].strip()
                i += 1
            out.append("<ul>" + "".join(f"<li>{inline(item)}</li>" for item in items) + "</ul>")
        else:
            words = []
            while i < len(lines) and lines[i].strip() and not re.match(r"```|#{1,4} |\||- ", lines[i]):
                words.append(lines[i].strip())
                i += 1
            if not words:
                raise ValueError(f"cannot read: {line}")
            out.append(f"<p>{inline(' '.join(words))}</p>")
    return "\n".join(out)


def codes():
    source = "".join(p.read_text(encoding="utf-8") for p in sorted((ROOT / "crates").glob("*/src/**/*.rs")))
    known = sorted(set(re.findall(r'"([PR]\d{4})"', source)))
    parts = ["# Codes\n\nWhat `stationowl explain` says about each finding: P for mistakes, R for what `review` finds.\n"]
    for name in known:
        done = subprocess.run([ROOT / "target/debug/stationowl", "explain", name], capture_output=True, text=True)
        if done.returncode == 0:
            title, _, text = done.stdout.strip().partition("\n")
            parts.append(f"## {title}\n\n{text}\n")
    if len(parts) < 20:
        sys.exit("site: the codes were not found")
    return "\n".join(parts)


START = """# stationowl

A plant written as a short text becomes process screens, tag and alarm lists, a simulator, tests and
a server that watches the real thing. An engineer or an AI agent changes the text, sees what the
change means, and applies it without a gap.

stationowl only reads from devices. It is not a safety system and is certified for nothing.

![A pump house, drawn from the text on the first page](PH.svg)

- [A first plant](1-first-plant.md): from ten lines of text to a screen with values.
- [Usual electrical devices](9-usual-devices.md): a meter, a relay, a transformer and a drive in a few lines.
- [A switchboard with two supplies](10-electrical-plant.md): which lines carry power, and a lost transformer.
- [What has to be done on the machines](11-maintenance.md): service by hours, starts and dates, and who did it.
- [The playground](playground/index.html) needs nothing installed: text on the left, the plant on
  the right, all of it in the browser.
"""


def main():
    if not (PLAYGROUND / "index.html").exists():
        sys.exit("site: run bash scripts/playground.sh first")
    shutil.rmtree(OUT, ignore_errors=True)
    OUT.mkdir(parents=True)
    pages = {"index": START}
    for path in sorted((ROOT / "docs" / "guide").glob("*.md")):
        pages[path.stem] = path.read_text(encoding="utf-8")
    for name in ("LANGUAGE", "CARD"):
        pages[name.lower()] = (ROOT / "docs" / f"{name}.md").read_text(encoding="utf-8")
    pages["codes"] = codes()
    titles = {name: re.search(r"^# (.+)", text, re.M)[1] for name, text in pages.items()}
    titles["index"] = "Overview"
    shutil.copy(ROOT / "docs" / "guide" / "screens" / "PH.svg", OUT / "PH.svg")
    version = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    for name, text in pages.items():
        links = "".join(f'<li><a href="{n}.html"{" aria-current=" + chr(34) + "page" + chr(34) if n == name else ""}>{inline(t)}</a></li>'
                        for n, t in titles.items())
        body = markdown(text).replace('src="screens/', 'src="')
        (OUT / f"{name}.html").write_text(f"""<!doctype html>
<!-- Copyright (C) 2026 Mustafa Keceli. All rights reserved. Proprietary: see LICENSE. -->
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(re.sub('[`*]', '', titles[name]))} · stationowl</title>
<link rel="icon" href="data:,">
<link rel="stylesheet" href="style.css">
</head>
<body>
<nav aria-label="Pages"><b>stationowl {version}</b><ul>{links}<li><a href="playground/index.html">Playground</a></li></ul></nav>
<main>
{body}
<footer>© 2026 Mustafa Keceli. All rights reserved.</footer>
</main>
</body>
</html>
""", encoding="utf-8")
    (OUT / "style.css").write_text(STYLE, encoding="utf-8")
    shutil.copytree(PLAYGROUND, OUT / "playground")
    broken = []
    texts = {p.name: p.read_text(encoding="utf-8") for p in OUT.glob("*.html")}
    for name, text in texts.items():
        for link in re.findall(r'(?:href|src)="([^"]+)"', text):
            if link.startswith(("http", "data:")):
                continue
            file, _, place = link.partition("#")
            if not (OUT / (file or name)).is_file():
                broken.append(f"{name}: {link}")
            elif place and f'id="{place}"' not in texts.get(file or name, ""):
                broken.append(f"{name}: {link}")
    if broken:
        sys.exit("site: links that lead nowhere\n" + "\n".join(broken))
    print(f"site: ok ({len(texts)} pages)")


if __name__ == "__main__":
    main()
