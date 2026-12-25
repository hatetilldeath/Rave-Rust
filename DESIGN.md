# Rave-Rust v0.16 — private watch room

## Direction contract
**THESIS:** A room for people who already know each other, not a streaming storefront. The v0.14/0.15 library presentation was explicitly rejected, despite fidelity to its comp; do not preserve the library scaffold or decorate the empty state.

**OWN-WORLD:** A quiet native Windows media tool. Restrained graphite canvas #121416, video stage #090B0D, narrow titlebar #1B1D20, conversation #1A1C1F, fields #25282C and divider #383D43. Segoe UI, light primary CTA #F0F1F3, muted #B4BBC5. Focus #AEBFD9 (dark focus on bright controls). Opaque, flat surfaces; no stock hero, blur or shell-thumbnail worker. The room is typically used in dim evening light.

**STORY:** Start by choosing a real local file or authorized direct URL. Enter an existing invitation separately. Only after a successful local file prepare does a real recent item become available; bundled demo is explicit and secondary. Native selection, setup, valid invitation, connection, people, synchronized video, chat; no provider or official room claims.

**FIRST VIEWPORT:** A single 610px (or W−64) task area, title 28px, file/URL controls, drag/drop hint, one divider and invitation action, optional actual recent row. No search or pretend catalog. In the room the 44px chrome contains a single actual media title, status and chat toggle. Video gets 840/1120 or 1110/1440px nominal width; minimum chat 270px at W=730, collapsible. Header has a compact real participant count & invitation control, one short row of actual names, then messages. Details replace chat when explicitly opened. Transport is one row at >=650 player width and a full-width seek + controls at narrow widths.

**FORM:** seed: none (pinned) — user explicitly asked to remove AI slop and authorized a new information architecture for private viewing, based on the independent runtime critique. No new comp tournament after rejected B. Code-led native Operate.

**FINISH:** "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"

## Behavior and boundaries
- Local picker cancel remains in start screen; file/drop sets the exact source without automatically opening media, setup has source first. A direct URL action clears PATH and focuses the field. Setup errors retain data; LAN versus same-PC scope stated. Official-shaped rave.link/rave.watch links only offer explicit Windows handoff; no native Rave service integration.
- No automatic demo selection, no startup asset decode/thumbnail worker, no full-window ambient decoration. Existing bundled watch-demo.mp4/png are authored silent test/demo assets preserved for explicit demo use and previous release compatibility. The PNG is not rendered by v0.16. No fake active catalog or chat.
- Real room roster count/names are derived from last room snapshot. “In room” only when connected; reconnect amber and guest role explicit, detailed terminal recovery in the player status region. Preserve actual vs queued seek, native video aspect, local audio and fullscreen. The review mode uses two explicit local fixture actors and actual TLS transport, not a public room or real user conversation.
- Keep v0.15 bounded chat outbox and ACK/reconnect semantics. Snapshot the SEND draft at native event time and clear only its matching editor revision, never erase a subsequent draft. Warn before intentional room exit with draft/pending/unconfirmed content. Actual exit clears the draft to avoid leakage across distinct rooms; never store conversation on disk. Invitation and message copy only explicit actions.
- Keep keyboard traversal of visible enabled controls, system high contrast and reduced-motion branch. No accessibility compliance claim without real assistive technology verification. DPI: retain incumbent Windows scaling behavior; do not modify the user's system settings to fabricate test cases.
- Verify captures at 730×520, 1120×650 and 1440×884/900. Review real first run, selected media, guest+host and empty conversation; separately stress wrapping and chat-hidden. All backend, wire, sync and media behavior remains independent from UI. Run release tests, strict Clippy, actual UI/chat smoke, private loopback TLS direct/delay and HTTP media, comparable hidden idle memory benchmark before final release.
