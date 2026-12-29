interface Answer { status: number; body: BodyInit | null; contentType?: string; headers?: Record<string, string>; }
type Handler = (request: { method: string; url: URL; init: RequestInit }) => Answer | Promise<Answer>;

export const json = (body: unknown, status = 200): Answer => ({ status, body: JSON.stringify(body), contentType: 'application/json' });
export const refused = (name: string, code: number, message: string, status: number): Answer => json({ error: { name, code, message } }, status);
export const nothing: Answer = { status: 204, body: null };

/** Answers the page's requests in place of the server; an aborted one rejects as in a browser. */
export const serve = (handler: Handler): void => {
  globalThis.fetch = async (input, init = {}) => {
    const url = new URL(String(input), 'http://lectrice.test');
    const { signal } = init;
    const aborted = () => new DOMException('Aborted', 'AbortError');
    if (signal?.aborted) throw aborted();
    const answer = await new Promise<Answer>((resolve, reject) => {
      signal?.addEventListener('abort', () => reject(aborted()), { once: true });
      Promise.resolve(handler({ method: init.method ?? 'GET', url, init })).then(resolve, reject);
    });
    return new Response(answer.body, { status: answer.status, headers: { ...(answer.contentType ? { 'Content-Type': answer.contentType } : {}), ...answer.headers } });
  };
};
