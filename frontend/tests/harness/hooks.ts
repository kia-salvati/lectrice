import { newContainer } from './browser.ts';
import { fileURLToPath } from 'node:url';
import { act, createElement, useLayoutEffect } from 'react';
import type { FunctionComponent } from 'react';
import { createRoot } from 'react-dom/client';
import { createServer } from 'vite';

const root = fileURLToPath(new URL('../..', import.meta.url));

/** The app's own modules as Vite builds them for the web page (`.env`), so the tests need no second resolver. Close it after the tests. */
export const openApp = async () => {
  const server = await createServer({ root, configFile: false, mode: 'test', appType: 'custom', logLevel: 'error', server: { middlewareMode: true, ws: false, watch: null }, optimizeDeps: { noDiscovery: true } });
  return { load: <Module>(path: string) => server.ssrLoadModule(path) as Promise<Module>, close: () => server.close() };
};

export interface Rendered<Props> {
  /** Does something to the page and waits until React and every settled promise are through. */
  after: (action: () => void) => Promise<void>;
  rerender: (props: Props) => Promise<void>;
  unmount: () => Promise<void>;
}

/** Runs a component that draws nothing. */
export const render = async <Props extends object>(Component: FunctionComponent<Props>, props: Props): Promise<Rendered<Props>> => {
  const reactRoot = createRoot(newContainer());
  const after = async (action: () => void) => {
    await act(async () => {
      action();
      // Requests settle over a few turns of the event loop.
      for (let turn = 0; turn < 5; turn += 1) await new Promise((resolve) => { setImmediate(resolve); });
    });
  };
  const rerender = (next: Props) => after(() => reactRoot.render(createElement(Component, next)));
  await rerender(props);
  return { after, rerender, unmount: () => after(() => reactRoot.unmount()) };
};

export interface RenderedHook<Props, Result> extends Rendered<Props> {
  /** What the hook returned in the last render. */
  readonly now: Result;
}

/** Runs one hook in a component of its own. */
export const renderHook = async <Props, Result>(useHook: (props: Props) => Result, props: Props): Promise<RenderedHook<Props, Result>> => {
  let latest: Result;
  const Probe = ({ hookProps }: { hookProps: Props }) => {
    const returned = useHook(hookProps);
    useLayoutEffect(() => { latest = returned; });
    return null;
  };
  const { after, rerender, unmount } = await render(Probe, { hookProps: props });
  return { get now() { return latest; }, after, rerender: (next) => rerender({ hookProps: next }), unmount };
};
