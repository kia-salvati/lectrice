import { useLayoutEffect } from 'react';
import { roomOfPlayer, useReservedRoom } from '../../hooks/reservedRoom';

/** A page, or what fills one, whose end stays free of the small player. For pages without a book's text, which has its own room at the end. */
export const PlayerRoom = ({ children, ...rest }: React.ComponentPropsWithoutRef<'div'>) => {
  const room = useReservedRoom(roomOfPlayer);

  // What gets the focus with Tab stops above the player, too.
  useLayoutEffect(() => {
    const { style } = document.documentElement;
    style.scrollPaddingBottom = `${room}px`;
    return () => {
      style.scrollPaddingBottom = '';
    };
  }, [room]);

  return <div {...rest} style={room > 0 ? { paddingBottom: room } : undefined}>{children}</div>;
};
