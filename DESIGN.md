# Rave-Rust v0.14 — B Content-first

Mode: Operate. The user rejected v0.13's material/card-heavy presentation and explicitly chose B from five independent full-surface concepts. v0.13 (0c9c289) remains in Git and the old release archive, as an anti-reference. This is a replacement visual world, not a mix of the other concepts.

## Visual identity and purpose

The chosen media is the visual material. People who want to watch together see their real playable local item and its available preview first. No fake public rooms, unsupported platform providers, stock hero, decorative gradient, glossy action grid, or borrowed Rave assets. Source rail on the left, chosen media in the center, explicit single Create action; when the room opens the rail disappears, video and conversation dominate. This is a native independent Rave-Rust client, not a Rave login or room catalog.

Palette: canvas #111315; header and library rail #1B1D20; room chat/transport #1A1C1F; field #24272A; border #383D43; text #F0F1F3; secondary #B4BBC5; focus #AEBFD9; primary CTA #F0F1F3 / #121416 ink. Accent only for focus / active state / connection. Matte opaque surfaces, 1px dividers, no full-window blur or gradients. The video letterbox alone may be subtly tinted once from a permitted cached thumbnail. Fullscreen video background stays black. System high contrast always wins, no permanent motion. Original vector paths, 18–22px icons, Segoe UI 18px wordmark, selected media 24/22, body 13–15, metadata 12–13.

## Measured approved geometry

The selected B comps are real separate 1120×650 and 730×520 reference mockups. The owned watch-demo.png is the same authored bundled silent demo, not a crop of the mockup.
- Header 44px everywhere; logo left 20, forms/room Back and divider then wordmark at 62.
- Lobby rail clamp(round(W×.216),190,250), source rows 86/126/166, divider y216, native search x18 y264 h34, real media rows y309, 58h. Left controls preserve keyboard order, focus separately from selected row; no repeated invitation action.
- Main preview x rail+24 (20 for compact), right same gutter, y100..H−83, contain 16:9 (real thumbnail aspect contained inside); 1120×650 frame 830×467 at 266/100, 730×520 frame 500×281 at 210/128. Main filename/meta footer, single white Create 198×45 / 176×45 at H−65. Only known demo details, unknown recent metadata omitted. Empty search disables Create; local/URL/official handoff sources remain accessible. For real selected recent only cache-only local Windows thumb, no playback or extraction just to preview; missing thumbnail displays honest fallback.
- Room panel clamp(round(W×.28),285,350): 314 at1120, 285 at730. Header y44, title/status y44..83, video viewport 83..H−72, actual Media Foundation HWND preserves source aspect. Flat tray 72. Play/back/fwd/time left; local volume and fullscreen right. Preserve actual vs queued seek indicators.
- Chat right matte graphite. Invite/link + privacy/title, tabs, history through composer; short latest history bottom-aligned, long history retains real scroll anchor and unread. All UI state/permissions continue from the existing typed backend; no fake controls.
- Setup shares graphite, left Back/title, 7px field radius, same role/validation/loading/error semantics and real external link handoff, no account/password field for official Rave links.

## Behavioral and performance constraints

The media row selection is inert: no auto-load, hash, play, or room side effects. Create captures the selected source at press time (queued event identity), opens setup, validates exact file at appropriate step. Actual recent source is still session-local, set only after successful media preparation. Cancel releases the prepared decoder; preview cache is one bounded, one-shot shell request for an existing authorized fixed-volume recent, no new process, network, frame polling, or URL/forced extraction. Unknown or absent preview stays generic and clearly labeled.

Retain Windows native HWND controls, FFI, RoomBackend, TLS, protocol, rapid host-control and synchronization. Design is independent from stream provider support. Existing finite hover/press, visible focus, reduced-motion and system high-contrast. Check actual native captures 1120/730/wide, long chat/read/unread, exact selected item, no-match, create/join/handoff, delayed loopback and memory before release.
