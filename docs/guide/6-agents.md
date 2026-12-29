# With an AI agent

An agent needs two things: the language on one page and a way to look at its own work.

```console
$ stationowl card
…
```

`stationowl mcp <folder>` offers the commands that only look as tools (Model Context Protocol, over
the standard input). The agent changes the text; it cannot change a running plant, a person does
that with `apply`. With `--server 127.0.0.1:8420 --user <name>` it also sees the running plant, with
a user whose role is `view`; the password stands in the variable `STATIONOWL_PASSWORD`.

Most programs for agents take a setting like this one:

```json
{ "mcpServers": { "stationowl": { "command": "stationowl", "args": ["mcp", "/path/to/water"] } } }
```

A good way to work: write, `check`, `review`, `verify`, look at the screen as text, and `plan`
before anybody applies it.
