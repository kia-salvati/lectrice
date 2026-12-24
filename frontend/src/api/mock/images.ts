import type { CleanDocument, FigureImage } from '../../types/document';

/** Invented drawings standing in for rendered PDF regions. The ids look like the server's (a hash plus an extension). */
const SIGNALS_SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="520" viewBox="0 0 640 260">
  <rect width="640" height="260" fill="#ffffff"/>
  <g fill="none" stroke="#1c1f24" stroke-width="2" stroke-linejoin="round">
    <rect x="40" y="60" width="150" height="100" rx="10" fill="#f3f3ef"/>
    <rect x="245" y="60" width="150" height="100" rx="10" fill="#f3f3ef"/>
    <rect x="450" y="60" width="150" height="100" rx="10" fill="#f3f3ef"/>
    <path d="M190 110h55M395 110h55" stroke="#5b636d"/>
  </g>
  <circle cx="172" cy="76" r="9" fill="#c4372c"/>
  <path d="M278 100h84M278 120h56" stroke="#1d5fae" stroke-width="6" stroke-linecap="round"/>
  <path d="M500 112l18 18l34-40" fill="none" stroke="#1e6b35" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>
  <g font-family="system-ui, sans-serif" font-size="16" fill="#1c1f24" text-anchor="middle">
    <text x="115" y="196">Red dot</text><text x="320" y="196">Blue line</text><text x="525" y="196">Green tick</text>
  </g>
  <g font-family="system-ui, sans-serif" font-size="14" fill="#5b636d" text-anchor="middle">
    <text x="115" y="218">needs you now</text><text x="320" y="218">in progress</text><text x="525" y="218">done</text>
  </g>
</svg>`;

const SUPPORT_MAIL_SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="720" height="540" viewBox="0 0 240 180">
  <rect width="240" height="180" fill="#ffffff"/>
  <path d="M30 20v130h190" fill="none" stroke="#1c1f24" stroke-width="2"/>
  <g fill="#1d5fae"><rect x="48" y="40" width="26" height="110"/><rect x="88" y="66" width="26" height="84"/><rect x="128" y="96" width="26" height="54"/><rect x="168" y="118" width="26" height="32"/></g>
  <g font-family="system-ui, sans-serif" font-size="11" fill="#5b636d" text-anchor="middle">
    <text x="61" y="166">week 1</text><text x="101" y="166">week 2</text><text x="141" y="166">week 3</text><text x="181" y="166">week 4</text>
  </g>
</svg>`;

export const SIGNALS_FIGURE: FigureImage = { id: '5c1e0b7a94d2463f8a0e6b1d27c3f958.png', width: 1280, height: 520, columnShare: 1 };
export const SUPPORT_MAIL_FIGURE: FigureImage = { id: 'a47d92e3180b4c6f9d5e3a7c1b0f2e64.png', width: 720, height: 540, columnShare: 0.45 };

const SVG_BY_ID: ReadonlyMap<string, string> = new Map([[SIGNALS_FIGURE.id, SIGNALS_SVG], [SUPPORT_MAIL_FIGURE.id, SUPPORT_MAIL_SVG]]);

export const findMockImage = (imageId: string): Blob | null => {
  const svg = SVG_BY_ID.get(imageId);
  return svg === undefined ? null : new Blob([svg], { type: 'image/svg+xml' });
};

const PAGE_WIDTH = 1018;
const PAGE_HEIGHT = 1440;
const PAGE_LINE_CHARS = 62;

const escapeXml = (text: string): string => text.replace(/[<>&]/g, (sign) => `&#${sign.charCodeAt(0)};`);

/** The page's own sentences set as a printed page, with a running header and the page number. */
export const makeMockPage = (document: CleanDocument, pageIndex: number): Blob => {
  const text = document.blocks.flatMap((block) => block.sentences).filter((sentence) => sentence.pageIndex === pageIndex).map((sentence) => sentence.text).join(' ');
  const lines = text.match(new RegExp(`.{1,${PAGE_LINE_CHARS}}(\\s|$)`, 'g')) ?? [];
  const label = document.pages.find((page) => page.index === pageIndex)?.label ?? String(pageIndex);
  const rows = lines.map((line, at) => `<text x="130" y="${240 + at * 38}">${escapeXml(line.trim())}</text>`).join('');
  return new Blob([`<svg xmlns="http://www.w3.org/2000/svg" width="${PAGE_WIDTH}" height="${PAGE_HEIGHT}">
    <rect width="100%" height="100%" fill="#fff"/><path d="M130 150h758" stroke="#5b636d"/>
    <g font-family="Georgia, serif" font-size="26" fill="#1c1f24"><g font-style="italic" font-size="22"><text x="130" y="130">${escapeXml(document.title)}</text></g>${rows}<text x="509" y="1370" text-anchor="middle">${label}</text></g>
  </svg>`], { type: 'image/svg+xml' });
};
