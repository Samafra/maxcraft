# Phase 1.14.Y — Time Configuration preview binding

Accepted start/end, NTSC (30), PAL (25), Film (24), Custom FPS, playback speed and Loop now drive the existing preview counter, slider, track and transport. Cancel leaves accepted values unchanged. Changed accepted settings stop playback and clamp the current frame. Equal and negative endpoints supported; long ranges use bounded tick density. No keyframes or animation engine. Time Display, Real Time and Active Viewport Only remain drafts. No persistence migration, dependencies or Actions. Local validation pending.
