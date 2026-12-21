# Frontend standards

These rules guide new and changed screens. [Design principles](design-principles.md)
define Bokhylle's visual identity; this document defines navigation, forms,
states, and review criteria. Prefer the simplest existing component that meets
the task over a new abstraction.

## Navigation and content

- Organize pages around the person's task, not database keys or service names.
  Keep the main navigation for reading and library tasks; put administrator
  sections inside Settings.
- Give a substantial Settings section its own URL. Use ordinary links with a
  visible current page and browser back behavior. Reserve tabs and segmented
  controls for nearby views of the same task.
- Use a text-based section navigation beside the content on wide screens and
  a labeled section picker on narrow screens. Do not make a long row of
  horizontally scrolling tabs.
- Give each page one clear heading and short purpose. Put actions and feedback
  next to the section they affect. An overview shows status and a route to fix
  it; detailed diagnostics live with the relevant setting.
- Author pages return to the browse view that opened them, preserving its
  search and filters. Use a stable library link when opened directly.
- Back and Forward preserve expanded browsing lists and scroll positions,
  including horizontal shelves. Keep cached book data scoped to the current
  profile and clear it when the session ends. Recheck restored Library pages.
- In book detail sheets, make the available acquisition choice the primary
  button. Show other actions as visible secondary buttons, and expose toggles
  such as Like with a pressed state.
- On phones, stack book acquisition actions at full width and give Like and
  Not for me an equal-width row below. Keep the primary acquisition action first.
- Notifications can be dismissed individually. Keep approval requests visible
  until decided, update the unread badge on dismissal, and preserve keyboard
  focus when a notification disappears.
- Use typography, whitespace, and hairline rules for hierarchy. A surface
  should signal interaction or state, following the design principles.
- Use the shared editorial SearchField for page searches, including Books and
  Authors. Keep compact search fields for pickers and dialogs.
- Reserve space between search controls and empty states. Loading controls
  that disappear on an empty result should appear only after the first result
  arrives, so a blank library does not flash irrelevant filters.
- Keep Profile task sections separate: reading preferences, reader delivery,
  taste, integrations, and account security. The overview links to each task.
- Library browse controls sit on the scope row. On wider screens show Format
  and Language as quick filters when those facets exist, then More filters for
  Collection, Series and Subject, then Sort; each control shows its current
  value and opens the shared menu with that choice checked, not the browser's
  select list. On phones show Filters and Sort as one row of 48px buttons,
  with every filter in the Filters sheet and Format and Language as chips.
  Facet lists show their six most common choices with Show all, offer search
  from 13 choices, and never scroll inside the panel. Mark only a choice that
  narrows the results; choosing it again clears it. Applied filters appear as
  removable pills below the controls. Keep the controls mounted while results
  reload, offer Sort and filters only where they change the list, and show
  publication tabs only when the library has both books and comics.

## Forms and feedback

- Keep the application navigation visible while page modules load. Use the
  shared `LoadingState` for new content placeholders: reserve space immediately,
  reveal the visual and status announcement after 200 ms, and hide placeholder
  shapes from assistive technology. Match book, author, and series placeholders
  to their content, including the book header's cover field, stacked mobile
  reading actions and personal action row, and respect reduced motion.
  Placeholders use the theme's gentle `animate-pulse`, never a stronger blink.
  Full-screen opening states before the app shell use `AppLoadingState`, the
  bookshelf mark with its shelving motion. Keep useful results visible
  during refreshes. Unknown or empty Library shelves use a loading message
  instead of invented books. Buttons and active acquisition steps may retain
  their inline spinners; show measured progress when it is available.

- Use visible labels and nearby hints. State whether a change takes effect
  immediately, after a restart, or only when an environment override is
  removed. Never imply that an overridden value is active.
- Keep secret values write-only. Show whether a secret is configured and make
  replacement explicit; never display or log the saved value.
- Save within the current section and show pending changes, success, and
  failure there. Warn before navigation discards edits. The current API saves
  one key at a time, so a failed multi-key save must reload persisted values
  and explain that earlier keys may have been saved.
- Keep action confirmation and Undo visible in the current viewport when the
  affected book or shelf disappears. Use the shared desktop popover/mobile sheet
  (`PopoverSheet`) for occasional book actions and library filters. Failed
  browsing requests retain useful results and offer a nearby retry; failures
  must not masquerade as empty shelves.
- Keep connection testing distinct from saving. Put its result beside that
  connection, with enough detail to act on a failure.
- Use consistent states: **Not configured**, **Checking**, **Connected**, and
  **Needs attention**. Configuration alone does not mean a service is healthy.
  Use text as well as color to convey status.

## Connections and future providers

- Separate services that **find** releases from clients that **download** them.
  Show each supported connection as a concise row with status and Configure;
  offer Test when it is configured. Show its fields in an editor only when
  needed.
- Initially allow one active download client per protocol. A torrent client
  and a Usenet client may both be active when Usenet support exists. Do not
  add setup controls for unsupported providers.
- Keep provider forms specific to their real settings. Introduce a shared
  provider configuration model when a second implementation demonstrates the
  common needs; the current flat settings API can serve the first UI change.

## Accessibility and responsive behavior

- Use [WCAG 2.2 Level AA](https://www.w3.org/TR/WCAG22/) as the target for
  changed UI. Prefer native links, buttons, inputs, and headings. Section
  navigation is a set of links, not an ARIA tab or menu widget; follow the
  [WAI-ARIA Authoring Practices](https://www.w3.org/WAI/ARIA/apg/patterns/)
  when a true widget is needed.
- Ensure keyboard access, visible focus, explicit field labels, and useful
  status announcements. Preserve reduced-motion behavior.
- Offer Skip to content before the main navigation. A new page focuses its main
  landmark; returning to a browse page restores the book link when available.
  Filter changes and opening a book sheet must not steal focus from the control.
- Mobile navigation and content padding share the same breakpoint and respect
  device safe areas. Shared buttons, icon buttons and choice controls provide
  48px targets on narrow phones.
- Header menus follow the same target sizes, fit short viewports, contain their
  scrolling, and return keyboard focus to their trigger on Escape. Keep request
  information above its decision buttons on phones.
- Small input, select, and textarea text is at least 16px on touch-capable devices;
  preserve larger editorial search text. Keep pinch zoom available. Search fields
  request the Search keyboard action.
- Use dynamic viewport height for the app shell and safe-area padding for the
  header, page gutters, mobile navigation, and sheets, including sheets without
  footers. Sticky browse controls use the shared app header height.
- Shared controls use brief, explicit color and transform transitions. Pointer
  press feedback stays subtle; keyboard and reduced-motion presses stay still.
  Browser chrome follows the resolved Paper or Ink canvas, including live system
  theme changes.
- Check the changed flow at a narrow mobile width and a desktop width, in
  Paper and Ink. Avoid horizontal page scrolling and keep controls easy to
  tap. Automated accessibility checks supplement keyboard review.

## Settings structure

| Section | Content |
| --- | --- |
| Overview | Concise library and connection status; links to the relevant section |
| Household | Members, roles, and child profiles |
| Library | Storage paths, scanning, file health |
| Getting books | Search sources, download clients, import policy, retries, download path checks |
| Metadata | Metadata and ratings providers, enrichment work |
| Delivery | Email and reader delivery |
| Server | Security, backups, logs, remaining maintenance |

Settings uses section routes and local save behavior with the existing API.
Getting books shows supported services as connection rows, with health checks
beside the settings they describe. The overview links to the relevant section
for details. Design each new client type against this layout when its behavior
is implemented.

## Review of a changed flow

- Run frontend lint and build.
- Exercise the primary action, save and failure states, and navigation with
  unsaved edits in a browser test when those behaviors change.
- Run the existing accessibility scan and manually check keyboard focus,
  narrow layout, and both themes on the changed pages.

The [design review](design-review.md) records the external guidance used for
these interaction details and the remaining device checks.
