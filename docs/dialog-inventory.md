# Windows and dialogs — phase 1.13.G

Reference: 3ds Max 2027 default English dark workspace; no matching measured reference captures. Preserve MaxCraft's current window and popup appearance: radius 6, outline 1, resize corner 12, clip margin 3, window shadow offset 10/20 blur 15, popup shadow offset 6/10 blur 8, spread 0. All pinned egui 0.31.1 values; colors and title bar algorithm unchanged. Existing full Visuals equality test retained.

All fifteen settings/editor dialog kinds (sixteen window identities including compact/slate) now have stable distinct language-neutral IDs. This intentionally separates their in-session geometry and scroll state; previously shared settings_dialog position/size is not reused. Floating workspace panels keep their existing IDs, size capture and persistence. No storage format changes.

Shared logical bounds reserve 48 points of screen size for chrome and 64 points of body height for footer. Preferred widths remain 400/840/960 subject to screen limits; minimum 180 x 100 bounded by screen. Body height is limited by the existing 75% screen fraction and available height minus footer reserve. Both-axis scrolling is enabled on the body while OK/Done and Cancel remain outside that scroll area. Existing inner editor scrolling stays intact. The status text and action row wrap if necessary. Window position constrained by egui. Extreme tiny screens, nested scrolling, title widths and actual widget minimum sizes can still impose limits; physical visual testing required.

No Apply button is invented: settings continue to commit on OK/Done, discard on Cancel, Escape or X, and remain session-only. No new engine operations. Existing labels, dispatch and finish semantics unchanged. Three new tests cover bounds, footer reservation and unique IDs. Existing transaction and viewport regression tests retained; execution pending.

User confirmed eight DPI checks successful on macOS. Exact reference and platform certification pending. No Actions.
