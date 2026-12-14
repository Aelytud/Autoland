# Session report: 2026-12-14 (Kronos platform)

Written by Claude Code at the end of an unattended session, just before the PC was shut down
as requested. It covers all five repos (KronosUI, Halcyon-Panel, Homemanager, Keto-Workspace,
Autoland), not only Autoland. You can delete this file once you have read it.

## Released

| Repo | Version | Commit / tag | GitHub CI | Release workflow |
|---|---|---|---|---|
| KronosUI | **v0.4.0** | `cfad700`, tag `v0.4.0` | green (UI, Rust, cargo-deny) | green, tarball attached |
| Homemanager | **v0.3.0** | `dcc2caa`, tag `v0.3.0` | green (all 4 jobs) | still running when last checked; result not readable (GitHub API rate limit) |
| Halcyon-Panel | **v0.3.0** | `6e78a9a`, tag `v0.3.0` | not visible (private repo, see below) | not visible |
| Keto-Workspace | **v0.3.0** | `fa303c1`, tag `v0.3.0` | not visible (private repo) | not visible |
| Autoland | **v0.3.0** | `4a082d2`, tag `v0.3.0` | not visible (private repo) | not visible |

**Please check:** the Actions tabs of Halcyon-Panel, Keto-Workspace and Autoland, plus the
Homemanager release run. `gh` is not installed and the three repos are private, so I could not
read their runs. Instead I ran an exact local copy of each `ci.yml` (fmt, clippy `-D warnings`,
tests, example config validation, schema drift, cargo deny, helm lint/template, web check /
lint:kronos / build) against the released kronos-ui 0.4.0 tarball. Every step passed for all
four apps. Homemanager's real GitHub CI was green on the same commit setup.

## What was done

### Logos (all four apps)
- Final picks after several rounds, all angular (horizontals, verticals and 45°) in warm oranges:
  - Halcyon: the lattice interlock.
  - Autoland: two narrow, thick descent chevrons over a landing pad.
  - Homemanager: a roof chevron over a diamond.
  - Keto: the open folder with the flap cut flush.
- Installed as `web/static/logo.svg` + `favicon.svg` in each app.
- The generator scripts were only in a temp folder and are gone after the shutdown. The SVGs in
  the repos are the source now.

### UI fixes from the screenshot list
- **Status dots removed everywhere.** The state is now a coloured word (kit `Status`, badge dots,
  Homemanager topology, Autoland home).
- **Sidebar notifications** have a thin vertical line instead of a dot, and open and close more
  softly.
- **Page headers are leaner:** no description line (it is the title's tooltip now) and no lone
  unlinked breadcrumb. The extra summary lines are gone:
  - Halcyon "2 of 5 online · 2 need you";
  - Halcyon node summary;
  - Keto "2 of 3 open".
- **Halcyon:**
  - Server cards put the address on its own line, with the load under it, so nothing is cut off.
  - The list view address column is wider.
  - Node roles are plain text.
- **Permissions** (AccessManager):
  - The level controls are as wide as their choices, so there is no empty stretch.
  - The active segment style is fixed.
  - "New group" and Refresh now sit on the Groups panel.
- **"Keyboard shortcuts"** was removed from the brand menu.
- **Halcyon create-server wizard:**
  - Steps slide left or right.
  - The footer buttons are real ghost/primary buttons ("Back", "Cancel", "All servers").
  - The small "← Servers" link at the top left is gone.
- **Keto and Autoland:** only the small parts got bigger (section labels, hints, meta text,
  buttons, keyboard hints, app icons, session rows); the layout width is unchanged.
- **Autoland:**
  - Kronos app icons are sized like the other brand marks.
  - Icons in "Where does it go?" are larger.
- **First load:** every app paints the theme background before the stylesheet arrives, so the
  white flash on the first visit is gone.

### Backend integration and mock removal
- An audit compared each app's UI with its Rust API. The gaps were then fixed, partly by an
  `agy` agent per repo (your suggestion) and checked by me. Examples:
  - **Halcyon:**
    - Pod errors are shown.
    - Memory unit parsing is fixed.
    - The wizard poll stops.
    - Permission guards were added.
    - Field errors are mapped.
    - Backup states and the zip/tar mismatch are fixed.
    - Notifications come from real state.
  - **Autoland:**
    - SSE reconnect with backoff.
    - Keto widget mounting.
    - A 401 loop is fixed.
    - The RBAC persistence notice.
  - **Homemanager:** bridge and WebSocket fixes.
  - **Keto:** real event handling and notifications.
- Full details are in each repo's commit diff.
- **The temporary mock layer is gone:**
  - `web/src/lib/mock/` in all apps;
  - `isMockData` / `createMockFetch` / `mockNotifications`;
  - the "Mock data / Use live API" pill (`DataSourceBanner`);
  - the kit's `dev/mock`;
  - Homemanager `/dev/widgets`;
  - Autoland `static/mock-icons`;
  - Keto `mock-stream.html`.
- **Halcyon DNS (from earlier in the session)** is included in the release: external-dns
  records per server, the name field in the create form, and the address card.

### Dependencies / CI
- `cargo deny` had been failing on main since v0.2.0. The causes were three new serde_json
  advisories and yanked serde/ecdsa versions. All five repos are updated (serde_json 1.0.157,
  serde 1.0.230, ecdsa 0.17.1), and KronosUI and Homemanager CI are green again.
- Apps use `@aelytud/kronos-ui` 0.4.0 from the GitHub release URL (lockfile integrity set by
  hand because of `allow-remote=none`).
- App Rust crates still pin `kronos-*` to tag v0.2.1 (unchanged; aligning them to v0.4.0 is a
  possible follow-up).

## Worth a look when you are back
1. **CI and release runs:** the three private repos and the Homemanager release (see the table).
2. **Autoland CSP:** the agent added `http:` to `connect-src` so the Keto widget can reach
   `browser_direct` Keto over plain HTTP. Remove it if you only use HTTPS.
3. **Agent changes:** the Halcyon backend and Homemanager bridge changes are fairly large
   (e.g. `k8s_pod.rs`, `routes/servers.rs`, `homemanager-bridges/*`). They pass clippy and the
   tests, but have not run against a real cluster or real devices yet.
4. **Open question from earlier:** what "zudem gibt mir mal" meant.

## State of the machine
- All work is committed and pushed. All five repos are clean and on `main`, with no local-only
  changes.
- The dev servers (ports 5302–5305) and the logo page (5306) were stopped by the shutdown.
