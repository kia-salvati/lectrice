const ID_BYTES = 16;

/** Not `crypto.randomUUID`: that needs a secure context, which not every webview grants the app's own scheme. */
export const newRequestId = (): string => Array.from(crypto.getRandomValues(new Uint8Array(ID_BYTES)), (byte) => byte.toString(16).padStart(2, '0')).join('');
