interface IconProps { size: number; children: React.ReactNode; }

export const Icon = ({ size, children }: IconProps) => (
  <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">{children}</svg>
);

export const PrevIcon = () => <Icon size={20}><path fill="currentColor" d="M6 5h2v14H6zM20 5v14L9 12z" /></Icon>;

export const NextIcon = () => <Icon size={20}><path fill="currentColor" d="M16 5h2v14h-2zM4 5v14l11-7z" /></Icon>;

export const PlayIcon = ({ size = 22 }: { size?: number }) => <Icon size={size}><path fill="currentColor" d="M7 4v16l14-8z" /></Icon>;

export const PauseIcon = ({ size = 22 }: { size?: number }) => <Icon size={size}><path fill="currentColor" d="M6 4h4v16H6zM14 4h4v16h-4z" /></Icon>;

export const WaitIcon = ({ size = 22 }: { size?: number }) => <Icon size={size}><circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" strokeWidth="2" strokeDasharray="14 8" /></Icon>;

export const MoreIcon = () => (
  <Icon size={20}>
    <circle cx="5" cy="12" r="2" fill="currentColor" />
    <circle cx="12" cy="12" r="2" fill="currentColor" />
    <circle cx="19" cy="12" r="2" fill="currentColor" />
  </Icon>
);

export const LocateIcon = () => <Icon size={20}><path fill="currentColor" d="M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zm9 3h-2.07A7 7 0 0 0 13 5.07V3h-2v2.07A7 7 0 0 0 5.07 11H3v2h2.07A7 7 0 0 0 11 18.93V21h2v-2.07A7 7 0 0 0 18.93 13H21v-2zm-9 6a5 5 0 1 1 0-10 5 5 0 0 1 0 10z" /></Icon>;

/** The way to the library, not to a page before (`UndoIcon`). */
export const BackArrowIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" d="M20 12H5M11 5l-7 7 7 7" /></Icon>;

export const GearIcon = () => (
  <Icon size={18}>
    <circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" strokeWidth="2" />
    <path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M10.2 5.1L10.5 2.3L13.5 2.3L13.8 5.1L15.6 5.9L17.8 4.1L19.9 6.2L18.1 8.5L18.9 10.2L21.7 10.5L21.7 13.5L18.9 13.8L18.1 15.5L19.9 17.8L17.8 19.9L15.6 18.1L13.8 18.9L13.5 21.7L10.5 21.7L10.2 18.9L8.5 18.1L6.2 19.9L4.1 17.8L5.9 15.5L5.1 13.8L2.3 13.5L2.3 10.5L5.1 10.2L5.9 8.4L4.1 6.2L6.2 4.1L8.4 5.9z" />
  </Icon>
);

/** Three lines with bullets: the chapters list. */
export const ListIcon = () => <Icon size={20}><path fill="currentColor" d="M4 6h2v2H4zm4 0h12v2H8zM4 11h2v2H4zm4 0h12v2H8zM4 16h2v2H4zm4 0h12v2H8z" /></Icon>;

export const ChevronIcon = () => <Icon size={16}><path fill="none" stroke="currentColor" strokeWidth="2" d="M9 6l6 6-6 6" /></Icon>;

export const UpIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" d="M6 15l6-6 6 6" /></Icon>;

export const DownIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" d="M6 9l6 6 6-6" /></Icon>;

export const EditIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M4 20l1-4L16 5l3 3L8 19zM14 7l3 3" /></Icon>;

export const CheckIcon = ({ size = 14 }: { size?: number }) => <Icon size={size}><path fill="none" stroke="currentColor" strokeWidth="2.2" d="M5 12l5 5 9-10" /></Icon>;

export const FindIcon = () => <Icon size={16}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" d="M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM15.5 15.5L20 20" /></Icon>;

interface BookmarkIconProps {
  isFilled: boolean;
  /** Two lines are cut out of a filled one. */
  hasNote?: boolean;
  size?: number;
}

export const BookmarkIcon = ({ isFilled, hasNote = false, size = 16 }: BookmarkIconProps) => (
  <Icon size={size}>
    {hasNote
      ? <path fill="currentColor" fillRule="evenodd" d="M6 3h12a1 1 0 0 1 1 1v16.8l-7-5.2-7 5.2V4a1 1 0 0 1 1-1zM8.2 6.6h7.6v2H8.2zM8.2 10.8h7.6v2H8.2z" />
      : <path fill={isFilled ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M6 4h12v16l-6-4.5L6 20z" />}
  </Icon>
);

/** A page of the PDF. */
export const PageIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M6 3h8l4 4v14H6zM9 12h6M9 16h6" /></Icon>;

/** An arrow turning back: undo, and back after a jump. */
export const UndoIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" d="M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2" transform="translate(0 -3)" /></Icon>;

export const MoonIcon = () => <Icon size={14}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5z" /></Icon>;

export const MinusIcon = () => <Icon size={16}><path stroke="currentColor" strokeWidth="2" d="M5 12h14" /></Icon>;

export const PlusIcon = () => <Icon size={16}><path stroke="currentColor" strokeWidth="2" d="M5 12h14M12 5v14" /></Icon>;

export const CloseIcon = () => <Icon size={18}><path stroke="currentColor" strokeWidth="2" d="M6 6l12 12M18 6L6 18" /></Icon>;

/** A page with a plus: a PDF that is being added. */
export const AddPdfIcon = () => <Icon size={20}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" d="M13 3H6v18h12V8zM13 3v5h5M12 11.5v6M9 14.5h6" /></Icon>;

/** A loudspeaker with two waves. */
export const SpeakerIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" d="M4 9.5v5h3.5L12 19V5L7.5 9.5zM15.5 9a4.5 4.5 0 0 1 0 6M18 6a9 9 0 0 1 0 12" /></Icon>;

export const HeadphonesIcon = () => <Icon size={18}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M4 15v-2a8 8 0 0 1 16 0v2M4 14h3v6H4zM17 14h3v6h-3z" /></Icon>;

export const TrashIcon = ({ size = 18 }: { size?: number }) => <Icon size={size}><path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5" /></Icon>;

export const InfoIcon = ({ size = 20 }: { size?: number }) => (
  <Icon size={size}>
    <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" strokeWidth="2" />
    <path stroke="currentColor" strokeWidth="2" d="M12 11v6" />
    <circle cx="12" cy="7.5" r="1.2" fill="currentColor" />
  </Icon>
);

export const WarningIcon = () => (
  <Icon size={20}>
    <path fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" d="M12 3l10 18H2z" />
    <path stroke="currentColor" strokeWidth="2" d="M12 10v5" />
    <circle cx="12" cy="18" r="1.2" fill="currentColor" />
  </Icon>
);
