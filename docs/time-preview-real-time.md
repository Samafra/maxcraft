# Phase 1.14.Z — Real Time preview playback

The accepted Real Time checkbox controls the preview counter: enabled catches up elapsed frames (bounded to 1000 per update) and retains fractional elapsed time; disabled advances at most one frame per eligible repaint. Existing rate, speed, range and loop semantics remain. Accepting a changed mode stops playback through the existing PreviewTime comparison; Cancel preserves the accepted mode. Time Display and Active Viewport Only remain drafts; no animation evaluation or engine. Local checks pending.
