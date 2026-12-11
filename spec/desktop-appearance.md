# Desktop Visual and Layout Contract

**English** · [简体中文](./desktop-appearance.zh-CN.md)

The v3 prototype establishes warm paper, teal interactions, a vermilion seal, serif headings, and fine-divided lists. The final desktop interaction uses the system View menu and shortcut to switch between preview and JSON. The JSON editor has a single content surface.

## Workspace

- Keep the 60 px toolbar, 24 px seal, 16 px Chinese brand, 13 px filename and 12 px save status. Open and Export use 32 px controls. Do not show view-switch, search or formatting buttons. Retain macOS window controls and drag/double-click behavior; Windows uses its system title bar.
- Keep the 220 px theme rail and 230 px inspector, with 56 px headers and 14 px UI titles. Shared font resources remain; UI lists use the common sans face while branding and the résumé retain their typography.
- Theme rows remain 95 px with consistent thumbnails, 13 px two-line names, full-name tooltips and 12 px descriptions. Applied themes retain a fill and side mark. Hover and keyboard focus use an outline; omit per-row separators.
- Module rows are at least 44 px. Counts stay visible; secondary actions appear on hover or when focus is inside the row, retaining their layout space. Hidden controls do not receive pointer clicks. Tab reaches rows and actions; Enter/Space shares the same reversible path as clicks.

At widths of 1280 or more, use three rails. At 1024–1279, themes occupy a left overlay drawer and the right rail stays fixed. At 720–1023, both rails use drawers with at most one open. Show a drawer trigger only for a collapsed rail. Dismiss via backdrop or Esc. Selecting a section gives the document room, and selecting an insertion point opens the sections drawer as needed. Drawers leave scale, line wrapping, pagination, and fixed side coordinates intact. Crossing a breakpoint cancels temporary theme previews and animates the sidebar widths while keeping the paper near its current reading position. Minimum window size is 720 × 480. Forms scroll independently in short windows.

## Paper and Editing

Lay out at a fixed physical paper size and scale glyphs, rules, and hit coordinates together. Derive zoom from the center width and clamp it to 0.4–1.2 times 3 px/mm. Keep preview width stable during mode changes. Store zoom outside the resume and keep PDF independent of display scale.

The JSON editor retains its 930 px limit, 8 px corners, 13 px text, 21 px leading, soft wrapping and right padding. Save status appears only in the toolbar. The footer is reserved for diagnostics or draft-backup errors. Cmd/Ctrl+F formats; Cmd/Ctrl+Shift+F finds. Capture formatting only in the JSON document area, never in inspector text fields. Cmd/Ctrl+/ and the View menu switch views.

Preview forms extend about 32 px to each side of the document content, centered on it and at least 14 px inside the paper. At 440 px of field width, ordinary fields use two columns and descriptions and long links span both. Below that, use one column. The scroll area is at most 360 px and shrinks on short windows. Use a persistent thin scrollbar when needed and keep title and close outside the scrolling content. Preserve focus scrolling, undo, and schema safeguards.

Use a muted paper tint, a 1 px neutral stroke, 10 px corner radius, and one light shadow. The 14 px UI title includes a small icon and current entry title. The close target is 28 × 28. Content insets are 16 px, labels 12, field text 13, vertical field gaps 12, and column gaps 16. Inputs use 6 px corners and theme-colored focus borders without reflow. Group employer and role, start and end dates, and semantic pairs. Descriptions, addresses, and long links take the full width. Reuse the same styling for social accounts and list entries. Ensure at least 4.5:1 contrast on the actual surface including errors, dark themes, and middle-luminance palettes.

Click the full bounds of basics or an entry, including blank areas and line gaps, to open the form. Pointer motion never opens or closes it. Tab/Enter opens it; clicking outside or Escape closes it while preserving input and undo. Put optional basics image/address fields, work location/URL/description and education URL/score under More fields; populated fields stay visible. Validation text appears immediately below its input, with only a short form-level summary.

Add and remove controls use reversible opacity transitions of about 65 ms in and 85 ms out with stationary hitboxes. Remove controls appear with the relevant content hover. A fading remove control cannot delete after the pointer leaves. Hidden add controls cannot receive pointer or keyboard input. Visible hover or insertion controls work before the animation completes. Moving from content to its remove control preserves the hover target.

## Motion and Menus

Switch views in 360 ms. Collapse the 220 px left rail while sliding its fixed-width list left into a clip. Reverse that motion when showing themes. Keep toolbar and right rail position and width fixed. Retain the outgoing view for the first 62%, followed by a crossfade overlapping the rail's final motion. Reversal starts from the current geometry and opacity. At smaller widths without a permanent left rail, use an 80 ms center crossfade. Mode changes and the Open or Export menu close drawers.

Preview a theme after a 160 ms dwell. Leaving, scrolling, changing views, or invalidating a source cancels pending previews. Clicking applies immediately. Transition workspace and chrome colors over 160 ms from their current displayed values and correct contrast during the transition. Paper and typesetting use the new theme directly. Hover uses a fine outline and selection a fill and side mark. Trailing periods may be omitted in localized list descriptions without editing the theme. Chrome text, primary controls, and the brand seal meet 4.5:1 with a safe contrast fallback.

Read the system reduced-motion preference on both platforms. Reduced motion completes view and overlay transitions immediately. Clicked forms fade in over 160 ms and out over 120 ms. Pointer entry and exit do not change their state. Item handoff retains at most one noninteractive old layer for 90 ms.

Forms occupy an independent page overlay, without moving the paper or right rail. Structure changes do not replay arrival. Commit visible IME composition to the shared buffer and recovery draft before closing; retain invalid text and diagnostics without writing the original file. Upstream theme forms share theme-derived palette roles, field-local errors and optional-field grouping.

With invalid JSON and a last-valid preview, show a short read-only notice and a Go to error action that opens JSON at the issue. Disable structure actions in both the paper and rail. Keep the edited source and its last valid render recoverable while the user repairs the JSON. Toolbar and drawer actions support Tab, Enter, and Space with focus rings that do not move layout.

When a local draft exists, show Restore draft and Discard draft in the center without interrupting mode animation or altering toolbar/right rail geometry. Until the choice is resolved, allow viewing, switching views, and opening a different document. Disable edits, formatting, save, structure actions, and export. Restore the original draft revision. Discard clears only the current recovery slot and leaves the on-disk resume intact. Reject stale actions associated with an earlier document or revision.

The export menu offers PDF, DOCX, plain text, and Markdown with short descriptions. Arrow keys navigate, Enter exports, and Esc, outside click, or reactivating the button closes. The Open menu orders Open JSON, Open Folder, and New Resume. New also supports `⌘N` / `Ctrl+N`, preserving current theme and workspace directory while starting a new history and path. Confirm before discarding pending edits or a recovery draft. Start from `{"basics":{}}` and open the basics form in preview. The empty basics affordance is UI-only, and the file is created on first save.

The filename opens a compact switcher with directory JSON first and up to 12 deduplicated recent items showing filename and path. Scroll in short windows and support arrows and Enter. A failed open preserves the current document. Settings retain paths only. Directory browsing scope can be restored on launch. Default startup stays in preview with no auto-opened recent resume or popover. Cancellation, unresolved discard, and save failure leave recent history intact.

Load an explicitly supplied startup file and any previous folder scope after window creation. Open and refresh share a lightweight cancelable state in the center that preserves right rail geometry and allows switching views. Esc dismisses menus/drawers before canceling a read. Use a monotonically increasing generation to reject late success and error results. Cancellation invalidates the result. At most two reads may be in flight and further requests return an explicit limit message. While waiting, disable saving and competing document replacement. Text edits can continue and still require confirmation when results are ready. Restoring a directory changes browsing scope only and an unavailable directory preserves the current document. Startup theme and settings I/O are outside this contract.

## Acceptance

Preview undo/redo groups content editing and theme application in actual sequence. Hover and reapplying the same theme are excluded. Theme history holds validated in-memory snapshots independent of old folders and sources. JSON editing keeps its own text undo. An intervening source edit cannot be overwritten by stale content history. Opening or creating a resume starts fresh history.

Theme lists use one tab stop, Up/Down and Home/End to preview, Enter/Space to apply, and Escape to cancel. Leaving the list restores the applied theme. The source picker keeps focus, moves its highlight with arrows, commits only with Enter and scrolls long lists. Appearance and theme editing use the fixed inspector; returning restores the expanded module and scroll position, not a canceled insertion task.

Test intermediate frames in both directions, toolbar/right rail stability, proportional scale and hit testing, canceled theme dwells, keyboard export, and readable light and dark chrome. Allow up to 1 physical pixel of GPUI rounding. Verify Windows visuals, reduced motion, and IME independently on Windows. GPUI custom controls currently expose limited screen-reader semantics.
