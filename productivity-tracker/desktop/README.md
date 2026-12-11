# Productivity Tracker for the desktop

A desktop version of the Productivity Tracker web app, written in Rust with
[egui](https://github.com/emilk/egui). It has the same four views (Projects, Reports,
Timeline, Calendar), stopwatch and countdown timers, tasks with sub-tasks and estimates,
records, undo after delete, themes and accents, keyboard shortcuts and the guided tour.

It also runs as an **MCP server**, so an AI assistant can read and change the same data.

Backups use the web app's JSON format (version 2; version 1 files are read too). A backup
exported here imports into the web app, and a web backup imports here, with the same
merge-or-replace choice.

## Install

Needs Rust (stable) and `make`. From this folder:

```sh
make install
```

- macOS: puts "Productivity Tracker" in `~/Applications`; open it from Launchpad, Spotlight
  or Finder. Also adds the `productivity-tracker` command in `~/.local/bin`.
- Linux: puts the command in `~/.local/bin` and adds "Productivity Tracker" to the
  applications menu.

Other places: `make install APPDIR=/Applications PREFIX=/usr/local` (may need `sudo`).
`make uninstall` removes the app and the command; your data stays.
`make mcp-config` prints the lines that connect an assistant to the installed app.

Windows: `cargo install --path .` puts `productivity-tracker.exe` in `%USERPROFILE%\.cargo\bin`.

## Build and run without installing

```sh
make            # or: cargo build --release
./target/release/productivity-tracker
```

## Command line

```text
productivity-tracker                    open the window
productivity-tracker --mcp              run the MCP server on standard input and output
productivity-tracker --data FILE        use FILE instead of the default data file (any mode)
productivity-tracker --export FILE      write a backup in the web app's format and exit
productivity-tracker --import FILE      merge a web app backup and exit (add --replace to replace)
productivity-tracker --where            print the data file's path and exit
productivity-tracker --screenshot FILE.png [--view projects|project|reports|timeline|calendar|settings]
                                        save a picture of the window and exit
```

## Where the data lives

One JSON file holding the same `{ version, projects, tasks, records }` object the web app
keeps in the browser:

- macOS: `~/Library/Application Support/ProductivityTracker/data.json`
- Linux: `~/.local/share/ProductivityTracker/data.json` (or `$XDG_DATA_HOME`)
- Windows: `%APPDATA%\ProductivityTracker\data.json`

`--data FILE` or the `PRODUCTIVITY_DATA` variable points elsewhere. Theme, accent, timer mode
and the ticking-sound switch are kept beside it in `prefs.json`.

The window and the MCP server can run at the same time on the same file. Each re-reads the
file when the other has written to it, so an assistant's changes show up in an open window
within a second.

## Moving data between the web app and the desktop app

- Web to desktop: in the web app, Settings, Export backup. Here, Settings, Import backup,
  then Merge or Replace all.
- Desktop to web: here, Settings, Export backup. In the web app, Settings, Import backup.

Merge keeps current data and adds or updates rows by id. Replace all deletes current data
first. A version 1 file gets new ids on import, so merging it twice duplicates its rows (the
web app does the same).

## Connecting an assistant (MCP)

Settings in the window shows the exact entry for this computer, with a Copy button. It has
this form:

```json
{
  "mcpServers": {
    "productivity-tracker": {
      "command": "/full/path/to/productivity-tracker",
      "args": ["--mcp"]
    }
  }
}
```

For Claude Code: `claude mcp add productivity-tracker -- /full/path/to/productivity-tracker --mcp`

Tools the server offers:

| Tool | What it does |
| --- | --- |
| `get_state` | Projects, tasks and the running timer, with ids |
| `list_records` | Records in a time range, optionally for one project |
| `time_report` | Totals for this week, last 7 days, this month, last 30 days or all time, by project and by day |
| `create_project`, `update_project`, `delete_project` | Add, rename, recolour, archive, delete projects |
| `create_task`, `update_task`, `delete_task` | Tasks and sub-tasks; `"Write intro !25 min"` sets a 25-minute estimate. `update_task` with `project_id` or `parent_id` moves a task with its sub-tasks and their records. Both take `target_day` and `deadline` (`"YYYY-MM-DD"`) and `category` (`"urgent, important"`, `"important, not urgent"`, `"urgent, not important"`, `"not urgent, not important"`); `null` clears one |
| `start_timer`, `stop_timer` | Stopwatch, or a countdown with `minutes` |
| `add_record`, `update_record`, `delete_record` | Edit tracked time by hand |
| `export_backup`, `import_backup` | Web-compatible backups, to or from a file path or inline |

Times can be Unix seconds, `"YYYY-MM-DD HH:MM"` in local time, or RFC 3339.

## Fonts

The window uses the web app's fonts: Inter, Archivo, Geist Mono and Instrument Serif (SIL Open
Font License, `fonts/OFL.txt`). egui cannot read WOFF2 and draws a variable font at one weight
only, so `fonts/` holds static TTF copies, one per weight the app uses, made from `../fonts/` by
`tools/make_fonts.py`. Run `make fonts` after changing the web fonts.

## Differences from the web app

- Record start and end are typed as `YYYY-MM-DD HH:MM` instead of a date-time picker.
- The guided tour shows its cards as dialogs instead of pointing at each control.
- The ticking sound and the countdown chime play through the system's own player
  (`afplay` on macOS, `ffplay` or `mpg123` on Linux). Windows gets the chime as two beeps
  and no ticking.

## Tests

```sh
make test       # or: cargo test
```

`src/store_parity_tests.rs` ports the web app's store tests (`../tests/store.test.mjs`, 38
cases) one by one, so both stores follow the same rules. A few more cover a
web backup round trip and the task-length parser.

## Where this folder belongs

This folder is part of the source project, beside the web app it shares files with: the icons,
the ticking sound and the web fonts in `..`. The source project's `make` deploy leaves it out
(`--exclude desktop`), so it is not copied to GitHub Pages.
