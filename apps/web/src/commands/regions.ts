// Region navigation (SPEC-EDT-010 FR-12, open question 8). The shell's regions are React
// Aria landmarks (`Region` in packages/ui), so React Aria's landmark navigation handles F6
// and Shift+F6 for every region, the toast region included, before the shortcut handler
// sees the key. React Aria offers no stable function to start that navigation, so the
// "Next region" and "Previous region" menu commands send it the same key, marked as the
// application's own so that the shortcut handler ignores it and the command cannot run
// itself again.

const ownEvents = new WeakSet<Event>();

/** Whether the application sent `event` itself, rather than the user pressing a key. */
export function isOwnEvent(event: Event): boolean {
  return ownEvents.has(event);
}

// How long to wait for the menu that ran the command to close: about half a second.
const MAX_FRAMES = 30;

/** Moves focus to the next or previous region, from where focus is once menus have closed. */
export function moveToRegion(direction: "forward" | "backward") {
  // A menu that ran the command closes, hides the rest of the page from assistive
  // technology until then, and afterwards returns focus to its button. Wait for that.
  let frames = 0;
  const attempt = () => {
    const open = document.querySelector('[role="menu"], [aria-modal="true"]') !== null;
    // Between the menu closing and focus returning to its button, nothing has focus.
    const unfocused = document.activeElement === null || document.activeElement === document.body;
    if ((open || unfocused) && frames < MAX_FRAMES) {
      frames += 1;
      requestAnimationFrame(attempt);
      return;
    }
    const from = document.activeElement ?? document.body;
    const event = new KeyboardEvent("keydown", {
      key: "F6",
      shiftKey: direction === "backward",
      bubbles: true,
      cancelable: true,
    });
    ownEvents.add(event);
    from.dispatchEvent(event);
  };
  requestAnimationFrame(attempt);
}
