# Phase 1.14.AK — dialog and editor closeout

File request UI: sixteen existing menu action keys route to session drafts. No disk reads/writes, native picker, recent-file fabrication, scene reset, format parser or script loading. New/Reset remain unavailable, Open Recent and Summary Info report absence of scene data. MAX/FBX/OBJ/STL/ZIP/script labels are format intentions only, not claims of support. Keep Request Draft accepts the draft; Cancel discards it.

Render Setup: Renderer tab explicitly reports absence of a renderer. Render Elements supports seven independent pass drafts with add/delete/reorder/active/name, not actual rendering. Render Frame Window displays the accepted output aspect outline, channel selection and zoom/fit; no pixels, clipboard or image export. Existing Environment/Effects drafts remain unchanged.

Compact Material Editor: copy/paste/reset sample slot, shared browser access (adds nodes to Slate draft), browser clear search and node count. No material assignment or shader evaluation. Curve/Dope editors display accepted preview time/range, not actual tracks. Schematic remains empty. Script Editor supports duplicate, bounded close with discard confirmation, and literal case-sensitive match count; listener input can be cleared within its existing transaction. No file I/O or interpreter.

All changes use existing dialog transaction and theme metrics, with English/Spanish labels. No dependencies, storage format changes, engine crates or GitHub Actions. Local compilation, tests, Clippy, formatting and matched reference comparison pending.
