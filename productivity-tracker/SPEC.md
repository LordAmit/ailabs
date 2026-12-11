# Spec: Productivity Tracker

A single-user, no-account time tracker for personal use.
It is a static web app at the repository root that runs in the browser,
installs as a PWA, keeps its data in the browser, and is served from
https://daspoi.github.io/productivity/. The original Flask and SQLite backend is archived in
`old.backup.pyserver/` and is not developed further.

The reasons behind choices are in DECISIONS.md. Task status is in tasks/todo.md.

## Objective

User: one person tracking their own working time across a handful of projects.

Success: the user can start and stop a timer on a project or task, see where time went today,
this week and this month, correct mistakes by editing records, and back the data up to a JSON file.

### User stories

1. I can create, rename, recolor, archive and delete projects.
2. I can add optional tasks under a project, rename them, mark them done, delete them. Any delete can be undone for a few seconds from a bar at the bottom of the screen. A task can have sub-tasks, up to three levels. A parent with sub-tasks can have its own timer. The project view shows each task's time with its sub-tasks' time rolled in; reports stay by project. Deleting a task deletes its sub-tasks, and their records keep running under the project only. I can move a task to another project or under another parent task from Edit task; its sub-tasks and all their records move with it.
3. I can start a timer on a project or on a task. Starting a new timer stops the running one. Only one timer runs at a time.
4. I can see the running timer on every screen with a live clock and a stop button.
5. I can see a timeline of records grouped by day with per-day totals, and load earlier days. A record that crosses midnight appears under both days with that day's share.
6. I can add a record by hand, and edit or delete any record, including the running one.
7. I can see reports for this week, last 7 days, this month, last 30 days, and all time: total, active days, average per active day, a daily stacked bar chart by project, a weekly chart for the last 8 weeks, an hour-of-day chart, and a by-project breakdown.
8. I can see a month calendar with a total and project dots per day, and the records of a selected day.
9. I can export all data as JSON and import a JSON backup, which replaces all data. Import accepts only a version 1 backup with all three tables present.
10. The app survives a browser reload and a server restart without losing data. Several tabs of the app in one browser share the data: an edit in one appears in the others, and no tab overwrites another's edit.
11. I can switch between light, dark and system theme, and pick an accent color (teal, blue, purple). The choice persists across reloads in this browser.
12. I can toggle a continuous kitchen-timer ticking sound with one button. It plays until I toggle it off, independent of the timer, and keeps going when the tab is in the background. It is off on every page load.
13. Data is stored in this browser. Export writes a JSON backup; Import offers Merge, which combines the file with what is here, or Replace all. Two copies of the app, such as a phone and a desktop, get the same data by exporting on one and merging on the other. Backups from the archived server (version 1) import too.
14. I can install the app from GitHub Pages as a standalone app on desktop and phone. The installed copy works with no network.
15. I can start a countdown instead of a stopwatch: I pick the length (15, 25, 45, 60 minutes or any number up to 720), every play button then starts a countdown, and the record ends by itself at the planned end, even if the page was closed. A short chime plays if the page is open. I can stop it early. The last length is remembered.
16. The ticking sound is a standing toggle. It plays only while a stopwatch or countdown is running and stops when the record ends.
17. I can take a guided tour of eight cards: a welcome, the mode row, a play button, a card on tasks (Markdown lists and sub-tasks), the running bar, the tabs, and the Settings button for backup and theme. It starts from Settings, or from the empty Projects view until I have finished or skipped it once. It never starts by itself and changes no data: with no project or nothing running it shows a demo project card and a demo running bar that disappear when it ends.
18. I can use single-key shortcuts: ? shows the list, 1 to 4 switch views, N new project, A add a task to the open project, R add a record, S stops the timer or starts one on the open project or else the last tracked project, M switches stopwatch and countdown, left and right arrows move the Calendar month, comma opens Settings, Esc closes a dialog or goes back to the project list. Keys are ignored while typing in a field, while a dialog is open, and during the tour. The list is also in Settings under Help.
19. In the New task dialog I can paste text with line breaks to add one task per non-empty line. A leading list marker ("- ", "* ", "1. ", "1)", "[ ] ") is dropped. More than five lines ask for confirmation first. A single line pastes as usual.
20. I can give a task an estimate by ending its name with an exclamation mark and a length:
    "do blah !15 min", "do blah !15min", "do blah !15m", "do blah !1h", "do blah !1h30m",
    "do blah !1:30", "do blah !90". The length is stored in minutes, 1 to 720. A pasted list
    parses each line the same way. If the part after the last exclamation mark is not a length, or
    nothing precedes it, the whole text stays the name. Play on a task with an estimate starts a
    countdown of the estimate minus the time already tracked on that task, whatever the Stopwatch
    or Countdown chip is set to; the time left is kept in seconds. When the tracked time has reached
    the estimate, play starts a stopwatch. The task row shows the estimate, the time left, or how
    far over it is; sub-task time does not count toward a parent's estimate, and a completed task
    keeps the line. Edit task has an Estimate field in minutes; blank clears it. Its Name field
    parses a trailing length the same way, and a length there wins over the field.
21. I can give a task a target day (the date I plan to work on it), a deadline, and a category:
    "urgent, important", "important, not urgent", "urgent, not important" or "not urgent, not
    important". Each is optional and can be cleared. The task row shows the ones that are set.

The app never talks to a server. The archived backend is kept for reference only.

### Out of scope

Accounts, multi-user, sync or merge between the server and browser data (snapshots only), cloud
hosting of the server, notifications, Pomodoro cycle countdowns, billing or hourly rates, native
mobile apps, and any network exposure of the server beyond localhost.

## UI

- The header shows the app name "Productivity Tracker" as the heading in Geist Mono, with "Tracker" in the accent color, so the installed app is identifiable without a browser tab. Under it, the version as the smallest label, currently "version 0.1.0-alpha.6"; the string lives in index.html only. The header does not repeat the current view's name; the tabs show it.
- In project detail, the project's name is shown in Geist Mono under the mode row, above the colored total block.
- Navigation is a tab row under the title, in this order: Projects, Reports, Timeline, Calendar. Projects is the view shown on load. Each tab has an icon and a label.
- The New task, New sub-task and Edit task dialogs have a hint under Name that names the "!" form for an estimate; Edit task also has an Estimate (minutes) field with the placeholder "none".
- Edit task has, under Estimate, a Target day and a Deadline date field and a Category list ("None" and the four categories); a blank date or "None" clears the field. The desktop window's date fields are text fields that take YYYY-MM-DD. In the desktop window, New task and New sub-task have the same three optional fields, and a pasted list gives every new task their values; the web app's New task does not have them.
- In project detail, a task with a target day, deadline or category has a plan line under its name in the small uppercase monospace style: "Target Mon, Dec 14 · Deadline Fri, Dec 18 · urgent, important", leaving out what is not set; a date outside the current year carries the year. A done task's line-through covers the name only.
- Edit task has two lists under Category that move the task on Save. Project lists the projects that are not archived, plus the task's own. Parent task lists "None (top level)" and the tasks of the chosen project in tree order, indented, without the task itself, its sub-tasks, and any task under which the move would make a fourth level. Choosing another project resets Parent task to "None (top level)".
- Dialog Cancel and Delete buttons always work, even when a required field is empty.
- Enter in a dialog field saves (the Save button), never Cancel or Delete.
- No delete asks for confirmation. A delete happens at once and an undo bar at the bottom of the screen, above the running bar when that is visible, offers Undo for eight seconds. A new delete replaces the offer.
- All icons come from one inline SVG sprite in the page. No icon font, no text glyphs.
- Add actions are labeled buttons placed where the result appears: "+ New project" above the project list, "+ Add task" in project detail, "+ Add record" in Timeline and under the selected Calendar day. There is no floating button.
- The running timer bar is fixed at the bottom of the viewport.
- A mode row above the project list and in project detail: Stopwatch and Countdown chips. When Countdown is active a drawer slides out to the right with the length presets and a minutes field; choosing Stopwatch closes it. The running bar shows an hourglass and the time left, red under one minute.
- Visual style follows getartcraft.com/apps: no rounded corners, 1px hairline borders, inverted (ink on paper, paper on ink) primary buttons, small uppercase monospace labels with wide letter spacing. Fonts: Archivo for headings and large numbers, Inter for body text, Geist Mono for labels and times, Instrument Serif italic for empty states. The fonts ship with the app and are cached by the service worker, so the installed copy looks the same offline.
- Palette: light is ink #101014 on paper #f2f1ee; dark is paper on #121316. Accent default #2d81ff, with teal and purple alternatives. Running state uses a warm orange.
- In project detail, tasks are listed as a tree: sub-tasks are indented under their parent, each row shows its rolled-up time when there is any, then its estimate line in the small uppercase monospace style when it has one ("15M", "10M LEFT OF 15M", "OVER BY 3M OF 15M", hours as "1H30M"), and rows above the deepest level have a "+ Sub" link that opens the New sub-task dialog. The record dialog's task list is in the same order, indented.
- The guided tour dims the page, cuts a hole around the control it describes, and places a card under it (above it when there is no room). The card has a step counter, Skip, Back and Next (Done on the last card); arrow keys move and Esc leaves. The page under the tour is inert, so nothing in it can be clicked. The Theme card holds live theme and accent chips.
- The empty Projects view offers "Take the tour" as a bordered button in the accent color under "+ New project" until the tour has been finished or skipped once.
- The sliders button in the header opens the Settings dialog: a one-line note "Offline and privacy friendly. Made with ❤️ using Claude.", then Theme and Accent chips, then Data (Export, Import, New project, Add record) and Help (Guided tour, Keyboard shortcuts) as rows with a muted icon on the left of each label.
- The shortcut list is a dialog: a two-column grid of key caps in the monospace label style and plain descriptions, with a Close button.

## Tech Stack

| Layer | Choice |
|---|---|
| App | Vanilla JS, plain static files at the repository root, no build step; deployed as is into `productivity/` of the `daspoi.github.io` Pages repository |
| Storage | `store.js`: the data operations over one localStorage key |
| Offline and install | Service worker (network first, cache fallback) and a web app manifest |
| Charts | Inline SVG generated in JS |
| Sound | `sounds/kitchen-timer.mp3`, looped with an HTML audio element |
| Fonts | Archivo, Inter, Geist Mono, Instrument Serif, self-hosted Latin woff2 in `fonts/` (SIL OFL) |
| Archived backend | `old.backup.pyserver/`: Python, Flask, SQLite, pytest; reference only, the app does not call it |

## Commands

```
Dev:    make serve                      # python3 -m http.server 8000
Test:   make test                       # node --test tests/store.test.mjs
Check:  make check                      # node --check on app.js, store.js, sw.js
Deploy: make                            # check, test, rsync app files to ../../daspoi.github.io/productivity, then push there
Lint:   none configured
```

Archived server: see `old.backup.pyserver/README.md`.

## Project Structure

```
index.html            Single page shell, SVG icon sprite, theme bootstrap script, manifest link
app.js                All frontend logic (state, rendering, dialogs, theme, sound, data source switch)
store.js              Browser-side store with the same operations as the API
sw.js                 Service worker: shell cache, API never cached
manifest.webmanifest, icon.svg, icon-192.png, icon-512.png
style.css             Styles; dark and light themes and three accents via tokens
fonts.css, fonts/     Four self-hosted woff2 fonts and the SIL Open Font License
sounds/               kitchen-timer.mp3 (Pixabay, Pixabay Content License)
.nojekyll             GitHub Pages serves the files as they are
Makefile              deploy (default), check, test, serve
README.md             Run, install, data, timers, appearance, tests
SPEC.md               This file
DECISIONS.md          Decision log with alternatives considered
TODO.md               Deferred work
tasks/plan.md         Implementation plan
tasks/todo.md         Task list with acceptance criteria and status
tests/store.test.mjs  Store tests (node --test)
tests/MANUAL.md       Frontend manual checklist
old.backup.pyserver/  Archived Flask server: app.py, requirements, pytest tests, its database, README
```

## Data Model

```
projects: id, name, color, archived 0|1, created epoch
tasks:    id, project_id, parent_id|null, name, completed 0|1, created epoch, estimate minutes|null,
          target_day "YYYY-MM-DD"|null, deadline "YYYY-MM-DD"|null, category|null
records:  id, project_id, task_id|null, start epoch, end epoch|null, planned_end epoch|null
```

`parent_id` nests a task under another task of the same project, at most three levels deep. A move changes `project_id` and `parent_id` of the task, `project_id` of its sub-tasks, and `project_id` of every record that points at one of them. Stored data and backups without the field read as top-level tasks. `estimate` is a whole number of minutes, 1 to 720, or null; stored data and backups without it read as null. `target_day` and `deadline` are calendar dates written "YYYY-MM-DD", or null. `category` is one of "urgent, important", "important, not urgent", "urgent, not important", "not urgent, not important", written exactly so, or null. Stored data and backups without these three fields read as null.

Ids are UUID strings, so rows made on different devices never collide. Stored as one JSON object
under the localStorage key `productivity.data` with `version: 2`. Deleting a project removes its
tasks and records; deleting a task sets `task_id` to null on its records. A record with
`end == null` is the running timer; `planned_end` is set for countdowns. All times are Unix
seconds, UTC. The frontend converts to local time for display and splits records at local midnight
for day totals.

The backup file is the same three lists plus `version: 2` and `exported`. Version 1 backups
(integer ids, from the archived server or older copies) are accepted on import and on load; their
rows get fresh UUIDs with references rewritten.

Import has two modes. Replace discards local data first. Merge keeps local rows, adds rows whose
id is new, and overwrites rows whose id already exists with the file's version. After either, every
reference must resolve or the import is rejected and nothing changes, and if more than one record
is running only the one with the latest start stays open.

## Operations

`store.js` exposes `request(method, path, body)` with these paths. They are the routes of the
archived server, kept as the shape of the operations and so its tests still mirror the old ones.

| Method and path | Purpose |
|---|---|
| GET /api/state | projects, tasks, running record, server time |
| POST, PUT, DELETE /api/projects[/id] | project CRUD |
| POST, PUT, DELETE /api/tasks[/id] | task CRUD; POST takes optional `parent_id`, `estimate`, `target_day`, `deadline` and `category`; PUT takes `estimate`, `target_day`, `deadline` and `category` (null clears each) and, to move the task, `project_id` and `parent_id` (null is the top level); DELETE removes the subtree |
| POST /api/timer/start | ends any running record, starts a new one |
| POST /api/timer/stop | ends the running record, deletes zero-length records |
| GET /api/records?from=&to= | records overlapping the half-open range |
| POST, PUT, DELETE /api/records[/id] | manual record CRUD |
| GET /api/export | JSON download of all tables, filename `productivity-backup.json` |
| POST /api/import | replaces all tables from a version 1 backup |

Errors carry a status: 400 for a missing or malformed field, 404 for an unknown project or record,
400 for a task that does not belong to the given project.

`POST api/timer/start` takes optional `minutes` (1 to 720) and sets `planned_end`. When the task has an
estimate, `minutes` is ignored: `planned_end` is the start plus the estimate minus the seconds in the
task's own ended records, or absent when nothing is left. `store.js` also exports `parseTaskLine(text)`,
which splits "name !length" into `{ name, estimate }`; the dialogs call it. Before every
request the store closes any running record whose `planned_end` has passed, with
`end = planned_end`. `PUT api/records/:id` accepts `planned_end`. Import accepts records without it.
`POST api/import?mode=merge` merges; without the query it replaces. A task whose parent is missing, in another project, deeper than three levels or part of a cycle is rejected with 400, on create and on import.

A `target_day` or `deadline` that is not a real date written "YYYY-MM-DD", or a `category` outside the four, is refused with 400 on create, on update (nothing changes, including the other fields of the same request) and on import. `store.js` exports the four categories as `CATEGORIES`.

`PUT api/tasks/:id` with `project_id` or `parent_id` moves the task with its sub-tasks. With `project_id` of another project and no `parent_id`, the task goes to the top level of that project. The move is refused with 400, and nothing changes, including the other fields of the same request, when the parent is missing, is in another project than the target, is the task itself or one of its sub-tasks, or when the moved tree would pass three levels. An unknown project is 404. Undo after a delete is a merge import of the rows taken before the delete.

The frontend calls `api(method, path, body)`, a thin wrapper over `store.request`. No network
request is made for data.

## Code Style

Vanilla JS, no framework, no build. Small functions, early `fail(status, message)` on bad input in
the store, one route per operation:

```js
'POST api/tasks': b => {
  const name = (b.name || '').trim(), pid = asInt(b.project_id);
  if (!name || pid == null) fail(400, 'name and project_id required');
  checkProjectTask(pid);   // 404 unknown project, 400 task outside project
  const t = { id: nextId('tasks'), project_id: pid, name, completed: 0, created: now() };
  data.tasks.push(t); return t;
},
```

`S` holds all UI state, each view has one `renderX()` function that rebuilds its HTML and rebinds
handlers. User text goes through `esc()` before it enters HTML. Icons come from the SVG sprite via
`icon(name)`. Preferences (theme, accent, start mode, minutes, tick, tour seen) are one localStorage object;
theme and accent become `data-theme` and `data-accent` on `<html>`.

## Testing Strategy

- `tests/store.test.mjs` with `node --test`: the store against an in-memory storage. Every operation has at least one success test and one bad-input test.
- The archived server keeps its pytest suite in `old.backup.pyserver/tests/`.
- Frontend checks are manual: `tests/MANUAL.md` covers the four views, the three dialogs, the midnight split, themes, the ticking sound, backup, the guided tour, and the keyboard shortcuts.

## Boundaries

- Always: keep every URL relative, keep the app working with no server, run the store tests before declaring a task done, escape user text before it reaches the DOM.
- Ask first: changing the stored data or the backup JSON format, adding a dependency or a build step, adding a network call.
- Never: add accounts or telemetry, edit `old.backup.pyserver/` for features, clear the user's stored data.

## Success Criteria

1. `python3 -m http.server` at the repository root serves a working app; the four views render without console errors. The same files under https://daspoi.github.io/productivity/ behave the same.
2. Every store operation fails with a status, never throws an unlabelled error, for missing or invalid input.
3. Export then import on a fresh browser produces identical state and records.
4. A record spanning midnight shows the same per-day split in Timeline, Calendar and Reports.
5. The page title and the header label read "Productivity Tracker".
6. `node --test tests/store.test.mjs` passes with at least one success and one failure test per operation.
7. Importing `{}` or a file without `version: 1` is rejected and leaves existing data untouched.
8. Theme and accent choice survive a reload, and every view is readable in both themes.
9. Navigation is a tab row with SVG icons; there is no floating button; every add action is a labeled button next to the list it adds to.
10. The page installs as a standalone app from Chrome on desktop and Android and from Safari on iOS, and the installed copy opens with the network off.
11. A 1-minute countdown ends 60 seconds after start with `end == planned_end`, also when the tab was closed in between; stopping early or starting something else ends it at that moment instead.
12. With the tick toggle on, the sound plays only while a record runs and stops when it ends.
13. A version 1 export from the archived server imports without error.
14. Merging the same backup twice adds nothing the second time; merging a backup from another device adds its rows and keeps local ones; a backup whose rows reference a missing project is rejected and local data is unchanged.
15. Data saved by an earlier version of the app (integer ids) opens without loss and is rewritten with UUID ids.
16. The app makes no network request for data: with the network off, every view, dialog and import works.
17. The guided tour runs through all eight cards from Settings and from the empty Projects view, and the stored data is byte-for-byte the same before and after it.
18. Every shortcut in the list does what it says, and no key does anything while a text field has focus.
19. Pasting three lines into New task creates three tasks in that order and closes the dialog; pasting one line only fills the field; declining the confirmation for six lines creates nothing.
20. A task, a sub-task and a sub-sub-task can be made; a fourth level is refused. Time on the sub-sub-task shows on all three rows. Deleting the top task removes all three, and their records stay with the project.
21. Deleting a record, a task or a project shows the undo bar; Undo within eight seconds brings back every row, records with their task links included; after eight seconds the bar is gone and the delete stands.
22. A task with a sub-task and records on each, moved to another project from Edit task, appears there with the sub-task under it, and the records of the two tasks are counted under the new project in Reports. A move that would make a fourth level, put a task under a parent of another project, or put it under its own sub-task is refused and the stored data is the same as before.
23. A task given a target day, a deadline and a category in Edit task shows all three on its row in both apps and keeps them through export and import; clearing them removes the line. A backup or data file from before these fields opens with all three empty.
