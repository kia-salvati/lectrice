/** "1,284": counts as the screens show them. */
export const formatCount = (value: number): string => value.toLocaleString('en');

/** "1 page", "1,284 pages" */
export const formatPages = (count: number): string => `${formatCount(count)} ${count === 1 ? 'page' : 'pages'}`;

/** "34 %": a percent with a space before the sign, as in the Android app. */
export const formatPercent = (percent: number): string => `${percent} %`;
