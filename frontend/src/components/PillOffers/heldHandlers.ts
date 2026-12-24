/** For something that goes by itself: it stays while the pointer or the keyboard's focus is on it. A click leaves the focus there, too, but holds nothing. */
export const heldHandlers = (onHeldChange: (held: boolean) => void) => ({
  onPointerEnter: () => onHeldChange(true),
  onPointerLeave: () => onHeldChange(false),
  onFocus: (event: React.FocusEvent) => {
    if (event.target.matches(':focus-visible')) onHeldChange(true);
  },
  onBlur: () => onHeldChange(false),
});
