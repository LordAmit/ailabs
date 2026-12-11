# Manual frontend checklist

Run `python3 -m http.server 8000` at the repository root and open http://localhost:8000.
About 15 minutes.

## Views

- [ ] Header shows "PRODUCTIVITY TRACKER" as a small label above the view title on every view
- [ ] Tabs under the title read Projects, Reports, Timeline, Calendar in that order; Projects is open on load
- [ ] Tabs show an icon and a label each; the active tab is underlined in the accent color
- [ ] New project dialog: leave the name empty and press Cancel; the dialog closes. Same for Edit task with the name cleared and Delete.
- [ ] New project dialog: type a name and press Enter; the project is created. Edit task: change the name and press Enter; the task is renamed, not deleted. Same for Edit record.
- [ ] Narrow window (under 400px): tabs stack icon over label, nothing overflows
- [ ] Timeline: empty state shows "Create a project first" with a "+ New project" button that opens the dialog
- [ ] Projects: "+ New project" above the list; create one, it opens in detail with 0m total
- [ ] Timeline: "+ Add record" at the top opens the record dialog
- [ ] Calendar: select a past day, "+ Add record" opens the dialog pre-filled with that day 09:00 to 10:00
- [ ] No floating button anywhere; the running bar is not overlapped
- [ ] Projects: play on the card starts a timer; the running bar appears with a live clock
- [ ] Projects: stop from the running bar; the record shows in Timeline under Today
- [ ] Reports: switch all five periods; totals, daily chart, weekly chart, hours chart, by-project bar render
- [ ] Calendar: today is outlined, the selected day lists its records, month arrows work

## Dialogs

- [ ] Project dialog: rename and recolor, the card updates
- [ ] Task dialog: add, rename, mark done (strikethrough), delete
- [ ] Record dialog: add a manual record, edit its times, delete it; end before start shows an alert

## Midnight split

- [ ] Add a manual record from yesterday 23:30 to today 00:30
- [ ] Timeline shows it under Yesterday (30m) and Today (30m)
- [ ] Calendar shows 30m on each of the two days and the same 30m row under each selected day
- [ ] Clicking either Timeline row opens the full 23:30 to 00:30 record

## Themes and type

- [ ] Headings render in Archivo, body in Inter, labels and times in a monospace; the empty state is italic serif
- [ ] No rounded corners anywhere; buttons, cards, chips, dialog and calendar cells are rectangles with 1px borders
- [ ] Save buttons are inverted: dark on light theme, light on dark theme
- [ ] Settings: Theme System follows the OS setting; Light and Dark override it
- [ ] Settings: Accent Teal, Blue, Purple recolor chips, play buttons, the + button, the weekly chart
- [ ] Reload: theme and accent persist, no flash of the other theme
- [ ] In Light: all four views, the running bar, and all three dialogs are readable; date inputs are light
- [ ] In Dark: same check

## Countdown

- [ ] Projects view shows the mode row: Stopwatch active by default
- [ ] Tap Countdown: a drawer slides out on the right with 15, 25, 45, 60 and a minutes field; tap Stopwatch: it slides away
- [ ] Type 1 in the minutes field, press play on a project: running bar shows an hourglass and 1:00 counting down, red under 0:60
- [ ] Tap a preset: it becomes active and the minutes field clears
- [ ] At zero: chime, running bar disappears, Timeline shows a 1m record
- [ ] Start a 1-minute countdown, close the tab, reopen after two minutes: no running bar, a 1m record exists
- [ ] Start a countdown, press stop early: record ends at the stop time
- [ ] Reload: Countdown and the chosen length are still selected

## Ticking sound

- [ ] With nothing running, press the timer button: it turns accent color, no sound
- [ ] Start a stopwatch or countdown: ticking starts; switch tabs for 30 seconds: no gaps
- [ ] Stop the record: ticking stops, button stays on
- [ ] Press the button again: off; start a record: no sound

## Install and offline

- [ ] No badge next to the title and no Data source row in Settings; the Settings heading is followed by the "Offline and privacy friendly" line, and every Data and Help row has an icon on the left
- [ ] Chrome address bar shows an install icon; install; the app opens in its own window
- [ ] Installed copy: turn Wi-Fi off, open it; the page loads with the same fonts and everything works

## Backup

- [ ] Export downloads `productivity-backup.json`; it contains `"version": 2` and string ids
- [ ] Import shows a dialog with counts and date, and the buttons Cancel, Merge, Replace all
- [ ] Replace all with that file restores the same data
- [ ] Create a new project, then Merge the same file: the new project stays, nothing is duplicated
- [ ] In a second browser profile (or private window) create a project, export, Merge it here: both sets of projects are present
- [ ] Import of an empty `{}` file shows an error and changes nothing

## Guided tour

- [ ] Fresh browser (no data): the empty Projects view shows "Take the tour" under "+ New project"; it opens the tour with a demo "Example project" card and the mode row
- [ ] Cards 1 to 8: welcome (centered), mode row, play button, tasks (centered), running bar (demo bar with 12:34), tabs, settings button (Backup), settings button (Theme with live chips); the counter reads "n of 8"
- [ ] Clicking the dimmed page or the highlighted control does nothing; Skip leaves at any card; Back is disabled on card 1; the last button reads Done
- [ ] Arrow keys move between cards; Esc leaves
- [ ] On the Theme card, tap Dark then Purple: the page changes behind the card
- [ ] After Done or Skip: the demo card and demo bar are gone, "Take the tour" is gone from the empty state, and Settings, Help, Guided tour starts it again
- [ ] With a project and a timer running: the tour points at the real play button and the real running bar; stored data (DevTools, localStorage `productivity.data`) is unchanged afterwards
- [ ] Phone width: every card fits on screen next to its control

## Keyboard shortcuts

- [ ] Press ?: the list opens; press ? again or Esc: it closes. Settings, Help, Keyboard shortcuts opens the same list
- [ ] 1, 2, 3, 4 switch to Projects, Reports, Timeline, Calendar
- [ ] N opens New project; type a name containing n, t, r, s: the letters go into the field and nothing else happens
- [ ] Open a project, press A: New task opens. Esc closes it; Esc again returns to the project list
- [ ] R opens Add record
- [ ] With nothing running, S starts a timer on the open project, or on the last tracked project from the list view; S again stops it
- [ ] M toggles Stopwatch and Countdown with the drawer animation
- [ ] In Calendar, left and right arrows move the month
- [ ] Comma opens Settings
- [ ] During the tour, number and letter keys do nothing; arrows and Esc still drive the tour

## Paste tasks

- [ ] Open a project, + Add task, paste three lines "- Read\n- Write\n3. Email": the dialog closes and three tasks Read, Write, Email appear
- [ ] + Add task, paste a single line: it lands in the field, nothing is created until Save
- [ ] Paste six lines: a confirmation asks "Create 6 tasks?"; Cancel creates nothing, OK creates six
- [ ] Edit an existing task and paste two lines: the field gets the text, no tasks are created

## Sub-tasks

- [ ] In a project, + Add task "Chapter 2"; on its row press + Sub, add "Related work"; on that row + Sub, add "Reading"; the "Reading" row has no + Sub
- [ ] Rows are indented one step per level; the running bar and play buttons work on all three
- [ ] Start a timer on "Reading", stop after a minute: all three rows show 1m; "Chapter 2" shows the sum of everything under it
- [ ] Start a timer on "Chapter 2" itself: allowed, and the time is added to its row only
- [ ] Add record: the Task list shows the three tasks indented in tree order
- [ ] Click "Chapter 2", Delete: all three rows disappear at once, the undo bar reads "Deleted "Chapter 2" and 2 sub-tasks"; Undo brings all three back with their time
- [ ] Export, then Import with Replace all: the tree comes back as it was

## Move a task

- [ ] Make projects "Thesis" and "Admin". In Thesis: "Chapter 2" with sub-task "Related work" with sub-task "Reading", and a top-level task "Notes". Track a minute on "Reading"
- [ ] Click "Notes": Edit task shows Project "Thesis" and Parent task "None (top level)"; the Parent task list offers "Chapter 2" and "Related work", not "Reading" and not "Notes"
- [ ] Choose "Related work", Save: "Notes" is now indented under "Related work"
- [ ] Click "Chapter 2": the Parent task list offers only "None (top level)"
- [ ] Choose Project "Admin", Save: the three rows and "Notes" are gone from Thesis; Admin shows the same tree with its time; Reports counts the minute under Admin
- [ ] Click "Reading" in Admin, choose Parent task "None (top level)", Save: it is a top-level row and keeps its time
- [ ] Edit a task, change only the name, Save: the task stays where it was
- [ ] New task and New sub-task have no Project or Parent task list

## Estimates

- [ ] + Add task, type "write intro !15 min": the row reads "write intro" with "15M" on the right; "draft!25min" (no space) also works
- [ ] + Add task, type "Ship it!": the name keeps the mark and there is no estimate line
- [ ] Paste three lines, two ending in "!20" and "!1h": three tasks, two with estimate lines ("20M", "1H")
- [ ] With Stopwatch selected, play on "write intro": the running bar shows the hourglass and 15:00 counting down; stop after a minute: the row reads "14m left of 15m"
- [ ] Add record on "write intro" of 20 minutes: the row reads "over by 6m of 15m"; play now starts a stopwatch, with Countdown selected too
- [ ] Play on a task without an estimate with Countdown 25 selected: a 25 minute countdown, as before
- [ ] Edit task on "write intro": the Estimate field shows 15; clear it, Save: the line is gone and play starts a stopwatch; Edit again, type "write intro !45" in Name with 30 in the field, Save: the row reads "45M"
- [ ] Mark "write intro" done: the estimate line stays
- [ ] Export, then Import with Replace all: the estimates come back

## Target day, deadline and category

- [ ] Edit task on a task: Target day, Deadline and Category sit under Estimate; Category offers None and the four categories
- [ ] Set target day to a day this week, deadline to a day next year, category "Urgent, important", Save: the row shows "TARGET <day> · DEADLINE <day>, <year> · URGENT, IMPORTANT" under the name
- [ ] Clear the target day only, Save: the line keeps the deadline and category
- [ ] Mark the task done: the name is struck through, the plan line is not
- [ ] Desktop: type "2026-02-30" as the deadline, Save: a message names Deadline and the YYYY-MM-DD form, and the task is unchanged
- [ ] Export, then Import with Replace all: the three fields come back; import a backup made before this change: its tasks have no plan line
- [ ] Clear all three, Save: the plan line is gone
- [ ] Desktop: + Add task shows Target day, Deadline and Category, all empty; Save with only a name: no plan line
- [ ] Desktop: + Add task, set a deadline and category, then paste three lines into Name: three tasks, each with the same plan line
- [ ] Desktop: + Sub on a task: the same three fields; the new sub-task gets the values given

## Undo

- [ ] Timeline: open a record, Delete; the bar reads "Deleted a 30m record" (or its length); Undo brings it back under the same day
- [ ] Project: Delete; the list returns and the bar names the project and its record count; Undo brings the project, its tasks and records back
- [ ] With a timer running, delete a record: the bar sits above the running bar, neither covers the other
- [ ] Delete a record and wait ten seconds: the bar goes away; reload: the record is gone
- [ ] Delete two records in a row, then Undo: only the second comes back
