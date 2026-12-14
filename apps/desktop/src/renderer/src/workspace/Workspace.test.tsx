// @vitest-environment jsdom
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { fakeApi, fakeTarget, FakePort } from '../../../../test/fake-renderer';
import { EngineClient } from '../engine-client';
import { createI18n } from '../i18n';
import { LINKS } from '@shared/links';
import { DEFAULT_SETTINGS, type Settings } from '@shared/settings';

import { Workspace } from './Workspace';

interface JobMessage {
  type: string;
  job: number;
  method: string;
  params?: Record<string, unknown>;
}

function setup(options: Parameters<typeof fakeApi>[0] = {}, settings: Partial<Settings> = {}) {
  const fake = fakeApi(options);
  const client = new EngineClient(fakeTarget().target);
  const port = new FakePort(() => undefined);
  client.attach(port as unknown as MessagePort);
  const i18n = createI18n();
  const onDialog = vi.fn();
  const tree = (patch: Partial<Settings>) => (
    <I18nextProvider i18n={i18n}>
      <Workspace
        api={fake.api}
        client={client}
        settings={{ ...DEFAULT_SETTINGS, ...patch }}
        onDialog={onDialog}
        welcome={(actions) => <div data-testid="welcome">{actions}</div>}
      />
    </I18nextProvider>
  );
  const view = render(tree(settings));
  const rerender = (patch: Partial<Settings>) => {
    view.rerender(tree(patch));
  };
  const jobs = () => (port.sent as unknown as JobMessage[]).filter((m) => m.type === 'job.start');
  const last = () => jobs().at(-1)!;
  const lastOf = (method: string) =>
    jobs()
      .filter((j) => j.method === method)
      .at(-1)!;
  const reply = (event: unknown, job = last().job) => {
    act(() => {
      port.receive({ type: 'job.event', job, event });
    });
  };
  return { fake, port, jobs, last, lastOf, reply, rerender, onDialog };
}

const FRAMES = ['a.tif', 'b.tif', 'c.tif'].map((name, i) => ({
  path: `/s/${name}`,
  name,
  width: 120,
  height: 80,
  format: 'TIFF',
  focusDistance: null,
  sharpness: [2, 0.5, 1][i],
  thumbnail: 'data:image/jpeg;base64,AA',
}));

/** Base64 of little-endian 16-bit values, as the engine sends depth maps. */
function depthData(values: number[]): string {
  const bytes = new Uint8Array(values.length * 2);
  const view = new DataView(bytes.buffer);
  values.forEach((v, i) => {
    view.setUint16(i * 2, v, true);
  });
  return btoa(String.fromCharCode(...bytes));
}

async function imported(open: string[] = ['/s'], settings: Partial<Settings> = {}) {
  const ctx = setup({ open }, settings);
  fireEvent.click(screen.getByTestId('open-folder'));
  await waitFor(() => {
    expect(ctx.jobs()).toHaveLength(1);
  });
  expect(ctx.last()).toMatchObject({
    method: 'stack.import',
    params: { paths: open, thumbnailSize: 192 },
  });
  ctx.reply({ type: 'progress', stage: 'import', done: 1, total: 3 });
  expect(screen.getByTestId('import-progress')).toHaveTextContent('Reading 1 of 3');
  ctx.reply({ type: 'result', result: { frames: FRAMES } });
  await screen.findByTestId('filmstrip');
  return ctx;
}

describe('Workspace', () => {
  it('imports frames and lets the user arrange them', async () => {
    const { fake } = await imported();
    expect(screen.getByTestId('frame-count')).toHaveTextContent('3 of 3 included');
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Frame 1 · a.tif');
    fireEvent.click(screen.getAllByTitle('b.tif')[0]!);
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Frame 2 · b.tif');
    fireEvent.click(screen.getByLabelText('Include b.tif'));
    expect(screen.getByTestId('frame-count')).toHaveTextContent('2 of 3 included');
    fireEvent.click(screen.getByLabelText('Move a.tif down'));
    expect(screen.getAllByTestId('frame')[1]).toHaveTextContent('a.tif');
    fireEvent.click(screen.getByLabelText('Move a.tif up'));
    expect(screen.getAllByTestId('frame')[0]).toHaveTextContent('a.tif');
    fireEvent.click(screen.getByText('Add…'));
    expect(fake.api.files.open).toHaveBeenLastCalledWith('files');
    fireEvent.click(screen.getByText('Clear'));
    // Unsaved frames: the user is asked first.
    expect(await screen.findByTestId('welcome')).toBeInTheDocument();
    expect(fake.api.project.confirmDiscard).toHaveBeenCalledWith(null);
  });

  it('handles empty selections, empty folders and drops', async () => {
    const ctx = setup({ open: [] });
    fireEvent.click(screen.getByTestId('open-files'));
    await waitFor(() => {
      expect(ctx.fake.api.files.open).toHaveBeenCalledWith('files');
    });
    expect(ctx.jobs()).toHaveLength(0);
    const workspace = screen.getByTestId('workspace');
    fireEvent.dragOver(workspace);
    expect(screen.getByText('Drop to add frames')).toBeInTheDocument();
    fireEvent.dragLeave(workspace);
    expect(screen.queryByText('Drop to add frames')).toBeNull();
    vi.mocked(ctx.fake.api.files.pathFor).mockImplementationOnce(() => '');
    const files = [new File([''], 'skip.txt'), new File([''], 'x.tif')];
    fireEvent.drop(workspace, { dataTransfer: { files } });
    await waitFor(() => {
      expect(ctx.jobs()).toHaveLength(1);
    });
    expect(ctx.last().params).toMatchObject({ paths: ['/dropped/x.tif'] });
    ctx.reply({ type: 'result', result: { frames: [] } });
    expect(await screen.findByTestId('banner')).toHaveTextContent(
      'No supported images were found there.',
    );
    fireEvent.click(screen.getByText('Dismiss'));
    expect(screen.queryByTestId('banner')).toBeNull();
  });

  it('renders with progress, cancellation, failures and flags', async () => {
    const ctx = await imported();
    fireEvent.change(screen.getByTestId('preset'), { target: { value: 'minerals' } });
    expect(screen.getByRole('radio', { name: /Depth Map/ })).toBeChecked();
    fireEvent.change(screen.getByTestId('preset'), { target: { value: 'custom' } });
    fireEvent.click(screen.getByTestId('render'));
    expect(ctx.last()).toMatchObject({
      method: 'stack.render',
      params: { order: 'given', method: 'depthmap', preset: 'minerals', previewSize: 2048 },
    });
    ctx.reply({ type: 'progress', stage: 'align', done: 1, total: 3 });
    expect(screen.getByTestId('render-progress')).toHaveTextContent('Aligning · 1 of 3');
    fireEvent.click(screen.getByTestId('cancel'));
    expect(ctx.port.sent.at(-1)).toEqual({ type: 'job.cancel', job: ctx.last().job });
    ctx.reply({ type: 'error', error: { code: 'cancelled', message: 'cancelled' } });
    await waitFor(() => {
      expect(screen.queryByTestId('render-progress')).toBeNull();
    });
    expect(screen.queryByTestId('banner')).toBeNull();

    fireEvent.click(screen.getByRole('radio', { name: /Weighted/ }));
    fireEvent.click(screen.getByTestId('render'));
    expect(ctx.last().params).not.toHaveProperty('preset');
    ctx.reply({ type: 'error', error: { code: 'failed', message: 'boom' } });
    expect(await screen.findByTestId('banner')).toHaveTextContent('Something went wrong: boom');
    expect(ctx.fake.api.log).toHaveBeenCalledWith('error', 'stack.render: failed: boom');

    fireEvent.click(screen.getByTestId('render'));
    ctx.reply({ type: 'error', error: { code: 'disconnected', message: 'gone' } });
    expect(await screen.findByTestId('banner')).toHaveTextContent(
      'The engine stopped unexpectedly',
    );

    fireEvent.click(screen.getByTestId('render'));
    ctx.reply({
      type: 'result',
      result: {
        width: 100,
        height: 80,
        method: 'weighted',
        preview: 'data:p',
        id: 99,
        kept: [],
        frames: [
          { index: 1, flags: ['Jump'] },
          { index: 7, flags: ['Failed'] },
        ],
      },
    });
    expect(await screen.findByTestId('flagged')).toHaveTextContent('Worth a look: b.tif');
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Result · 100 × 80 px');
  });

  it('previews another fusion choice and renders it in full', async () => {
    const ctx = await imported();
    fireEvent.click(screen.getByTestId('render'));
    // While the first render runs, the choice is locked.
    expect(screen.getByTestId('preset')).toBeDisabled();
    const full = (method: string, preview: string) => ({
      type: 'result',
      result: {
        width: 100,
        height: 80,
        method,
        preview,
        id: 1,
        kept: [],
        frames: [{ index: 2, flags: ['Jump'] }],
      },
    });
    ctx.reply(full('pyramid', 'data:full'));
    await screen.findByTestId('flagged');
    expect(screen.queryByTestId('preview-note')).toBeNull();

    // Choosing the shown setting again does nothing.
    fireEvent.change(screen.getByTestId('preset'), { target: { value: 'insects' } });
    expect(ctx.jobs().filter((j) => j.method === 'stack.preview')).toHaveLength(0);

    // A new method: a preview first, then the full render.
    fireEvent.click(screen.getByRole('radio', { name: /Weighted/ }));
    expect(ctx.last()).toMatchObject({
      method: 'stack.preview',
      params: { method: 'weighted', previewSize: 2048 },
    });
    ctx.reply({
      type: 'result',
      result: { width: 100, height: 80, method: 'weighted', preview: 'data:quick', proxy: true },
    });
    expect(await screen.findByTestId('preview-note')).toBeInTheDocument();
    expect(screen.getByTestId('flagged')).toHaveTextContent('c.tif');
    await waitFor(() => {
      expect(ctx.last().method).toBe('stack.render');
    });
    expect(ctx.last().params).toMatchObject({ method: 'weighted' });
    expect(screen.getByTestId('export')).toBeDisabled();
    // The choice stays open while the full render runs; another choice
    // cancels it, and a preview that comes too late is ignored.
    const running = ctx.last().job;
    fireEvent.click(screen.getByRole('radio', { name: /Depth Map/ }));
    expect(ctx.port.sent).toContainEqual({ type: 'job.cancel', job: running });
    const stale = ctx.last().job;
    fireEvent.click(screen.getByRole('radio', { name: /Pyramid/ }));
    const latest = ctx.last().job;
    ctx.reply(
      { type: 'result', result: { width: 1, height: 1, method: 'depthmap', preview: 'x' } },
      stale,
    );
    // Without reduced frames, the full render alone shows the result.
    ctx.reply({ type: 'error', error: { code: 'invalidRequest', message: 'none' } }, latest);
    await waitFor(() => {
      expect(ctx.last().method).toBe('stack.render');
    });
    expect(ctx.last().params).toMatchObject({ method: 'pyramid' });
    // The replaced render ends late: nothing changes.
    ctx.reply({ type: 'error', error: { code: 'cancelled', message: 'cancelled' } }, running);
    // The first render, the weighted one and this one; not the stale choice.
    expect(ctx.jobs().filter((j) => j.method === 'stack.render')).toHaveLength(3);
    expect(screen.queryByTestId('banner')).toBeNull();
    const pyramid = ctx.last().job;
    // Another choice replaces this render, which then finishes anyway.
    fireEvent.click(screen.getByRole('radio', { name: /Weighted/ }));
    ctx.reply({ type: 'error', error: { code: 'invalidRequest', message: 'none' } });
    await waitFor(() => {
      expect(ctx.last().method).toBe('stack.render');
    });
    expect(ctx.last().params).toMatchObject({ method: 'weighted' });
    ctx.reply(full('pyramid', 'data:late'), pyramid);
    ctx.reply(full('weighted', 'data:again'));
    await waitFor(() => {
      expect(screen.queryByTestId('preview-note')).toBeNull();
    });
    expect(screen.getByTestId('export')).toBeEnabled();
    expect(screen.getByRole('radio', { name: /Weighted/ })).toBeChecked();
  });

  it('follows the settings: memory, scratch folder and export choices', async () => {
    const ctx = await imported(['/s'], {
      memoryGb: 6,
      scratchFolder: '/scratch',
      exportDefaults: { extension: 'png', depth: 8, colorSpace: 'prophoto', stripPersonal: true },
    });
    fireEvent.click(screen.getByTestId('render'));
    expect(ctx.last().params).toMatchObject({
      memoryBudget: 6 * 2 ** 30,
      scratchFolder: '/scratch',
    });
    ctx.reply({
      type: 'result',
      result: {
        width: 100,
        height: 80,
        method: 'pyramid',
        preview: 'data:p',
        id: 2,
        kept: [],
        frames: [],
      },
    });
    fireEvent.click(await screen.findByTestId('export'));
    const dialog = screen.getByTestId('export-dialog');
    expect(within(dialog).getByTestId('export-format')).toHaveValue('png');
    expect(within(dialog).getByTestId('export-depth')).toHaveValue('8');
    expect(within(dialog).getByTestId('export-color')).toHaveValue('prophoto');
    fireEvent.change(within(dialog).getByTestId('export-format'), { target: { value: 'tif' } });
    vi.mocked(ctx.fake.api.files.saveAs).mockResolvedValueOnce('/out/r.tif');
    fireEvent.click(within(dialog).getByTestId('export-choose'));
    await waitFor(() => {
      expect(ctx.lastOf('stack.export')).toBeDefined();
    });
    ctx.reply({ type: 'result', result: { path: '/out/r.tif' } }, ctx.lastOf('stack.export').job);
    await waitFor(() => {
      expect(ctx.fake.api.settings.set).toHaveBeenCalledWith({
        exportDefaults: { extension: 'tif', depth: 8, colorSpace: 'prophoto', stripPersonal: true },
      });
    });
  });

  it('cannot render without included frames', async () => {
    await imported();
    for (const name of ['a.tif', 'b.tif', 'c.tif']) {
      fireEvent.click(screen.getByLabelText(`Include ${name}`));
    }
    expect(screen.getByTestId('render')).toBeDisabled();
    expect(screen.getByText('Include at least one frame.')).toBeInTheDocument();
  });

  it('exports with the chosen format and options', async () => {
    const ctx = await imported();
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply({
      type: 'result',
      result: {
        width: 100,
        height: 80,
        method: 'depthmap',
        preview: 'data:p',
        id: 3,
        kept: [],
        frames: [],
      },
    });
    fireEvent.click(await screen.findByTestId('export'));
    const dialog = screen.getByTestId('export-dialog');
    const format = within(dialog).getByTestId('export-format');
    fireEvent.change(format, { target: { value: 'jpg' } });
    expect(within(dialog).getByTestId('export-depth')).toHaveValue('8');
    fireEvent.change(format, { target: { value: 'dng' } });
    expect(within(dialog).getByTestId('export-color')).toBeDisabled();
    fireEvent.change(format, { target: { value: 'png' } });
    fireEvent.change(within(dialog).getByTestId('export-depth'), { target: { value: '8' } });
    fireEvent.change(format, { target: { value: 'tif' } });
    fireEvent.change(within(dialog).getByTestId('export-depth'), { target: { value: '16' } });
    fireEvent.change(within(dialog).getByTestId('export-color'), {
      target: { value: 'display-p3' },
    });
    fireEvent.click(within(dialog).getByLabelText(/Remove GPS/));
    fireEvent.click(within(dialog).getByLabelText(/depth map/));
    vi.mocked(ctx.fake.api.files.saveAs).mockResolvedValueOnce('/out/r.tif');
    fireEvent.click(within(dialog).getByTestId('export-choose'));
    await waitFor(() => {
      expect(ctx.lastOf('stack.export')).toBeDefined();
    });
    expect(ctx.fake.api.files.saveAs).toHaveBeenCalledWith('/s/a-stacked.tif', 'tif');
    expect(ctx.lastOf('stack.export').params).toEqual({
      id: 3,
      path: '/out/r.tif',
      depth: 16,
      colorSpace: 'display-p3',
      stripPersonal: true,
      depthMapPath: '/out/r-depth.png',
    });
    ctx.reply({ type: 'result', result: { path: '/out/r.tif' } }, ctx.lastOf('stack.export').job);
    expect(await screen.findByTestId('banner')).toHaveTextContent('Saved /out/r.tif');

    // Cancelled save dialog and a closed export dialog do nothing.
    const count = ctx.jobs().filter((j) => j.method === 'stack.export').length;
    fireEvent.click(screen.getByTestId('export'));
    fireEvent.click(within(screen.getByTestId('export-dialog')).getByTestId('export-choose'));
    await waitFor(() => {
      expect(ctx.fake.api.files.saveAs).toHaveBeenCalledTimes(2);
    });
    expect(ctx.jobs().filter((j) => j.method === 'stack.export')).toHaveLength(count);
    fireEvent.click(screen.getByTestId('export'));
    fireEvent.click(within(screen.getByTestId('export-dialog')).getByText('Cancel'));

    // Without the depth map, and a failing export.
    fireEvent.click(screen.getByTestId('export'));
    const again = screen.getByTestId('export-dialog');
    fireEvent.click(within(again).getByLabelText(/depth map/));
    vi.mocked(ctx.fake.api.files.saveAs).mockResolvedValueOnce('/out/q.tif');
    fireEvent.click(within(again).getByTestId('export-choose'));
    await waitFor(() => {
      expect(ctx.lastOf('stack.export').params).toMatchObject({ path: '/out/q.tif' });
    });
    expect(ctx.lastOf('stack.export').params).not.toHaveProperty('depthMapPath');
    ctx.reply(
      { type: 'error', error: { code: 'failed', message: 'disk full' } },
      ctx.lastOf('stack.export').job,
    );
    expect(await screen.findByTestId('banner')).toHaveTextContent('disk full');
  });

  it('reports failed imports', async () => {
    const ctx = setup({ open: ['/s'] });
    fireEvent.click(screen.getByTestId('open-folder'));
    await waitFor(() => {
      expect(ctx.jobs()).toHaveLength(1);
    });
    ctx.reply({ type: 'error', error: { code: 'failed', message: 'unreadable' } });
    expect(await screen.findByTestId('banner')).toHaveTextContent('unreadable');
    expect(screen.getByTestId('welcome')).toBeInTheDocument();
  });

  it('zooms, pans and loads full-resolution detail', async () => {
    const ctx = await imported();
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply({
      type: 'result',
      result: {
        width: 4000,
        height: 3000,
        method: 'pyramid',
        preview: 'data:p',
        id: 4,
        kept: [],
        frames: [],
      },
    });
    await screen.findByText('Result · 4000 × 3000 px');
    await waitFor(() => {
      expect(screen.getByTestId('zoom')).toHaveTextContent('20 %');
    });
    fireEvent.click(screen.getByTestId('actual-size'));
    expect(screen.getByTestId('zoom')).toHaveTextContent('100 %');
    await waitFor(() => {
      expect(ctx.last().method).toBe('result.tile');
    });
    ctx.reply({
      type: 'result',
      result: { x: 1600, y: 1200, width: 800, height: 600, image: 'data:t' },
    });
    expect(await screen.findByTestId('viewer-tile')).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText('Zoom in'));
    expect(screen.getByTestId('zoom')).toHaveTextContent('125 %');
    await waitFor(() => {
      expect(ctx.jobs().filter((j) => j.method === 'result.tile')).toHaveLength(2);
    });
    ctx.reply({ type: 'error', error: { code: 'failed', message: 'x' } });
    fireEvent.click(screen.getByLabelText('Zoom out'));
    const canvas = screen.getByTestId('viewer-canvas');
    fireEvent.wheel(canvas, { deltaY: -1, clientX: 10, clientY: 10 });
    fireEvent.wheel(canvas, { deltaY: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(canvas, { clientX: 5, clientY: 5 });
    fireEvent.pointerDown(canvas, { clientX: 5, clientY: 5 });
    fireEvent.pointerMove(canvas, { clientX: 50, clientY: 40 });
    fireEvent.pointerUp(canvas);
    // Panned far away: nothing visible, no new tile.
    fireEvent.pointerDown(canvas, { clientX: 0, clientY: 0 });
    fireEvent.pointerMove(canvas, { clientX: 100_000, clientY: 0 });
    fireEvent.pointerLeave(canvas);
    fireEvent.click(screen.getByText('Fit'));
    expect(screen.getByTestId('zoom')).toHaveTextContent('20 %');
    await waitFor(() => {
      expect(screen.queryByTestId('viewer-tile')).toBeNull();
    });
  });

  it('resizes the side panels and keeps their widths', async () => {
    const ctx = await imported();
    const grid = screen.getByTestId('filmstrip').parentElement!;
    expect(grid.style.gridTemplateColumns).toBe('280px 0px minmax(0px, 1fr) 0px 300px');
    const left = screen.getByTestId('splitter-filmstrip');
    expect(left).toHaveAttribute('role', 'separator');
    expect(left).toHaveAccessibleName('Width of the frame list');
    // Moving or releasing without a drag does nothing.
    fireEvent.pointerMove(left, { clientX: 500 });
    fireEvent.pointerUp(left);
    expect(ctx.fake.api.settings.set).not.toHaveBeenCalled();
    fireEvent.pointerDown(left, { clientX: 100, pointerId: 1 });
    fireEvent.pointerMove(left, { clientX: 160 });
    expect(left).toHaveAttribute('aria-valuenow', '340');
    expect(grid.style.gridTemplateColumns).toBe('340px 0px minmax(0px, 1fr) 0px 300px');
    // Dragged beyond the limit: the widest width.
    fireEvent.pointerMove(left, { clientX: 900 });
    fireEvent.pointerUp(left);
    expect(ctx.fake.api.settings.set).toHaveBeenLastCalledWith({
      panels: { filmstrip: 520, inspector: 300 },
    });
    fireEvent.doubleClick(left);
    expect(left).toHaveAttribute('aria-valuenow', '280');
    expect(ctx.fake.api.settings.set).toHaveBeenLastCalledWith({
      panels: { filmstrip: 280, inspector: 300 },
    });

    // The inspector is on the right: moving left widens it.
    const right = screen.getByTestId('splitter-inspector');
    fireEvent.keyDown(right, { key: 'ArrowLeft' });
    expect(right).toHaveAttribute('aria-valuenow', '316');
    fireEvent.keyDown(right, { key: 'ArrowRight' });
    expect(right).toHaveAttribute('aria-valuenow', '300');
    fireEvent.keyDown(right, { key: 'End' });
    expect(right).toHaveAttribute('aria-valuenow', '520');
    fireEvent.keyDown(right, { key: 'Home' });
    expect(right).toHaveAttribute('aria-valuenow', '260');
    fireEvent.keyDown(right, { key: 'a' });
    expect(right).toHaveAttribute('aria-valuenow', '260');
    fireEvent.pointerDown(right, { clientX: 500, pointerId: 2 });
    fireEvent.pointerMove(right, { clientX: 450 });
    fireEvent.pointerCancel(right);
    expect(right).toHaveAttribute('aria-valuenow', '310');
    fireEvent.doubleClick(right);
    expect(right).toHaveAttribute('aria-valuenow', '300');

    // Widths stored elsewhere (another window) are taken over.
    ctx.rerender({ panels: { filmstrip: 400, inspector: 360 } });
    expect(grid.style.gridTemplateColumns).toBe('400px 0px minmax(0px, 1fr) 0px 360px');
  });

  it('shows the sharpness of every frame', async () => {
    await imported();
    const metas = screen.getAllByTestId('frame-meta');
    expect(metas.map((m) => m.textContent)).toEqual([
      'Sharpness 100 %',
      'Sharpness 25 %',
      'Sharpness 50 %',
    ]);
    const curve = within(screen.getByTestId('sharpness-curve')).getByRole('img');
    expect(curve).toHaveAccessibleName('Sharpness of 3 frames; frame 1 is the sharpest.');
    // Without a size the pointer is at the first frame.
    fireEvent.pointerMove(curve, { clientX: 70 });
    expect(screen.getByTestId('curve-tip')).toHaveTextContent('Frame 1 · 100 %');
    vi.spyOn(curve, 'getBoundingClientRect').mockReturnValue({
      left: 10,
      width: 100,
    } as DOMRect);
    fireEvent.pointerMove(curve, { clientX: 60 });
    expect(screen.getByTestId('curve-tip')).toHaveTextContent('Frame 2 · 25 %');
    fireEvent.click(curve, { clientX: 200 });
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Frame 3 · c.tif');
    expect(screen.getByTestId('curve-selected')).toHaveAttribute('x1', '99');
    fireEvent.pointerLeave(curve);
    expect(screen.queryByTestId('curve-tip')).toBeNull();
    // Excluded frames are marked at the bottom of the curve.
    fireEvent.click(screen.getByLabelText('Include b.tif'));
    expect(screen.getByTestId('curve-excluded')).toHaveAttribute('d', 'M50.00 36V40');
  });

  it('shows which frame is in best focus where', async () => {
    const ctx = await imported();
    fireEvent.click(screen.getByLabelText('Include b.tif'));
    expect(screen.getByTestId('contributions')).toBeDisabled();
    fireEvent.click(screen.getByTestId('render'));
    const result = (preview: string) => ({
      type: 'result',
      result: { width: 300, height: 200, method: 'pyramid', preview, id: 5, kept: [], frames: [] },
    });
    ctx.reply(result('data:p'));
    await screen.findByText('Result · 300 × 200 px');
    const toggle = screen.getByTestId('contributions');
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await waitFor(() => {
      expect(ctx.last().method).toBe('result.depth');
    });
    expect(ctx.last().params).toEqual({
      method: 'pyramid',
      preset: 'insects',
      id: 5,
      maxSize: 1024,
    });
    const legend = screen.getByTestId('contribution-legend');
    expect(legend).toHaveTextContent('Measuring…');
    expect(legend).toHaveTextContent('Frame 1');
    expect(legend).toHaveTextContent('Frame 3');
    // 3 × 2 map pixels: frame a on the left, c on the right.
    ctx.reply({
      type: 'result',
      result: {
        width: 3,
        height: 2,
        frames: 2,
        data: depthData([0, 0, 65535, 0, 65535, 65535]),
      },
    });
    const map = await screen.findByTestId('contribution-map');
    expect(legend).toHaveTextContent('Click to select that frame.');
    expect(screen.getAllByTestId('frame-meta').map((m) => m.textContent)).toEqual([
      'Sharpness 100 % · share 50 %',
      'Sharpness 25 %',
      'Sharpness 50 % · share 50 %',
    ]);
    fireEvent.change(screen.getByTestId('contribution-opacity'), { target: { value: '50' } });
    expect(map.style.opacity).toBe('0.5');

    // The 300 × 200 result is centered at 100 % in the 800 × 600 viewer.
    const canvas = screen.getByTestId('viewer-canvas');
    fireEvent.pointerMove(canvas, { clientX: 250 + 250, clientY: 200 + 50 });
    expect(screen.getByTestId('contribution-tip')).toHaveTextContent('Frame 3 · c.tif');
    // Dragging pans; a click selects the frame.
    fireEvent.pointerDown(canvas, { clientX: 500, clientY: 250 });
    fireEvent.pointerMove(canvas, { clientX: 520, clientY: 250 });
    fireEvent.pointerUp(canvas);
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Result');
    expect(screen.getAllByTitle('a.tif')[0]).toHaveAttribute('aria-current', 'true');
    fireEvent.pointerDown(canvas, { clientX: 520, clientY: 250 });
    fireEvent.pointerUp(canvas);
    expect(screen.getAllByTitle('c.tif')[0]).toHaveAttribute('aria-current', 'true');
    // Off the image: no frame.
    fireEvent.pointerMove(canvas, { clientX: 5, clientY: 5 });
    expect(screen.queryByTestId('contribution-tip')).toBeNull();
    // The legend's controls do not pan the image.
    fireEvent.pointerDown(legend, { clientX: 1, clientY: 1 });
    fireEvent.pointerUp(canvas);

    // Off and on again: the map is still there.
    fireEvent.click(toggle);
    expect(screen.queryByTestId('contribution-legend')).toBeNull();
    expect(screen.getAllByTestId('frame-meta')[0]).toHaveTextContent(/^Sharpness 100 %$/);
    fireEvent.click(toggle);
    expect(screen.getByTestId('contribution-map')).toBeInTheDocument();

    // A new result whose map the engine cannot make.
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply(result('data:q'), ctx.lastOf('stack.render').job);
    await waitFor(() => {
      expect(ctx.jobs().filter((j) => j.method === 'result.depth')).toHaveLength(3);
    });
    ctx.reply(
      { type: 'error', error: { code: 'invalidRequest', message: 'none' } },
      ctx.lastOf('result.depth').job,
    );
    expect(
      await screen.findByText('Not available for this result. Render again.'),
    ).toBeInTheDocument();

    // A map that arrives after the overlay was switched off is dropped.
    fireEvent.click(toggle);
    fireEvent.click(toggle);
    const late = ctx.lastOf('result.depth').job;
    fireEvent.click(toggle);
    ctx.reply({ type: 'error', error: { code: 'invalidRequest', message: 'none' } }, late);
    ctx.reply(
      { type: 'result', result: { width: 1, height: 1, frames: 2, data: depthData([0]) } },
      late,
    );
    expect(screen.queryByTestId('contribution-legend')).toBeNull();
  });

  it('measures the histogram and shows clipping', async () => {
    const ctx = await imported();
    fireEvent.click(screen.getByTestId('render'));
    const result = (preview: string) => ({
      type: 'result',
      result: { width: 300, height: 200, method: 'pyramid', preview, id: 6, kept: [], frames: [] },
    });
    ctx.reply(result('data:p'));
    await waitFor(() => {
      expect(ctx.last().method).toBe('result.histogram');
    });
    expect(screen.getByTestId('histogram')).toBeInTheDocument();
    expect(screen.queryByTestId('clipped')).toBeNull();
    const bins = new Array<number>(256).fill(0);
    ctx.reply({
      type: 'result',
      result: {
        red: bins,
        green: bins,
        blue: bins,
        luminance: bins,
        highlights: 600,
        shadows: 0,
        pixels: 60_000,
      },
    });
    expect(await screen.findByTestId('clipped')).toHaveTextContent('Highlights 1.0 %');
    fireEvent.click(screen.getByTestId('clipping'));
    await waitFor(() => {
      expect(ctx.lastOf('result.tile').params).toMatchObject({ clipping: true, maxSize: 2048 });
    });
    // A new render: the next histogram; one that fails leaves none.
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply(result('data:q'), ctx.lastOf('stack.render').job);
    await waitFor(() => {
      expect(ctx.jobs().filter((j) => j.method === 'result.histogram')).toHaveLength(2);
    });
    expect(screen.queryByTestId('clipped')).toBeNull();
    ctx.reply(
      { type: 'error', error: { code: 'invalidRequest', message: 'none' } },
      ctx.lastOf('result.histogram').job,
    );
    // A histogram that arrives after its result was replaced is dropped.
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply(result('data:r'), ctx.lastOf('stack.render').job);
    await waitFor(() => {
      expect(ctx.jobs().filter((j) => j.method === 'result.histogram')).toHaveLength(3);
    });
    const late = ctx.lastOf('result.histogram').job;
    fireEvent.click(screen.getByTestId('render'));
    ctx.reply(
      {
        type: 'result',
        result: {
          red: bins,
          green: bins,
          blue: bins,
          luminance: bins,
          highlights: 0,
          shadows: 0,
          pixels: 1,
        },
      },
      late,
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(screen.queryByTestId('clipped')).toBeNull();
  });

  it('keeps results to flip between, renders every method and forgets results', async () => {
    const ctx = await imported();
    const reply = (method: string, id: number, kept: number[]) => {
      ctx.reply(
        {
          type: 'result',
          result: {
            width: 100,
            height: 80,
            method,
            preview: `data:${method}`,
            id,
            kept,
            frames: [],
          },
        },
        ctx.lastOf('stack.render').job,
      );
    };
    const renders = () => ctx.jobs().filter((j) => j.method === 'stack.render');
    fireEvent.click(screen.getByTestId('render-all'));
    expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'pyramid' });
    expect(ctx.lastOf('stack.render').params).not.toHaveProperty('preset');
    reply('pyramid', 1, []);
    await waitFor(() => {
      expect(renders()).toHaveLength(2);
    });
    expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'depthmap' });
    reply('depthmap', 2, [1]);
    await waitFor(() => {
      expect(renders()).toHaveLength(3);
    });
    reply('weighted', 3, [1, 2]);
    await waitFor(() => {
      expect(screen.getAllByTestId('result-entry')).toHaveLength(3);
    });
    const entries = () => screen.getAllByTestId('result-entry');
    // Newest first; the newest is shown.
    expect(entries().map((e) => e.textContent)).toEqual([
      expect.stringMatching(/^Weighted3 frames · /),
      expect.stringMatching(/^Depth Map3 frames · /),
      expect.stringMatching(/^Pyramid3 frames · /),
    ]);
    expect(entries()[0]).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(entries()[2]!);
    expect(entries()[2]).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:pyramid');

    // Removing a result; the engine says which are kept.
    fireEvent.click(screen.getByLabelText('Remove Depth Map'));
    await waitFor(() => {
      expect(ctx.last()).toMatchObject({ method: 'result.forget', params: { ids: [2] } });
    });
    ctx.reply({ type: 'result', result: { kept: [1, 3] } });
    await waitFor(() => {
      expect(entries()).toHaveLength(2);
    });
    fireEvent.click(screen.getByLabelText('Remove Weighted'));
    ctx.reply({ type: 'error', error: { code: 'failed', message: 'x' } });
    expect(entries()).toHaveLength(2);

    // Rendering every method stops when a render does not finish.
    fireEvent.click(screen.getByTestId('render-all'));
    const count = renders().length;
    ctx.reply(
      { type: 'error', error: { code: 'cancelled', message: 'cancelled' } },
      ctx.lastOf('stack.render').job,
    );
    await waitFor(() => {
      expect(screen.getByTestId('render-all')).toBeEnabled();
    });
    expect(renders()).toHaveLength(count);

    // Clearing the frames frees the results in the engine too.
    fireEvent.click(screen.getByText('Clear'));
    expect(await screen.findByTestId('welcome')).toBeInTheDocument();
    expect(ctx.lastOf('result.forget').params).toEqual({ ids: [1, 3] });
  });

  it('compares the result with the selected frame and other results', async () => {
    const ctx = await imported();
    // b.tif is not part of the results.
    fireEvent.click(screen.getByLabelText('Include b.tif'));
    const reply = (method: string, id: number, kept: number[]) => {
      ctx.reply(
        {
          type: 'result',
          result: {
            width: 100,
            height: 80,
            method,
            preview: `data:${method}`,
            id,
            kept,
            frames: [],
          },
        },
        ctx.lastOf('stack.render').job,
      );
    };
    fireEvent.click(screen.getByRole('radio', { name: /Weighted/ }));
    fireEvent.click(screen.getByTestId('render'));
    reply('weighted', 1, []);
    await screen.findByText('Result · 100 × 80 px');
    fireEvent.click(screen.getByRole('radio', { name: /Pyramid/ }));
    fireEvent.click(screen.getByTestId('render'));
    reply('pyramid', 2, [1]);
    await waitFor(() => {
      expect(screen.getAllByTestId('result-entry')).toHaveLength(2);
    });
    fireEvent.change(screen.getByTestId('compare'), { target: { value: 'split' } });
    const options = () =>
      Array.from(
        screen.getByTestId('compare-with').querySelectorAll('option'),
        (o) => o.textContent,
      );
    expect(options()).toEqual(['Frame 1 · a.tif', 'Weighted']);
    await waitFor(() => {
      expect(ctx.last()).toMatchObject({
        method: 'frame.tile',
        params: { path: '/s/a.tif', frame: 0, id: 2, x: 0, y: 0, width: 100, height: 80 },
      });
    });
    ctx.reply({ type: 'result', result: { x: 0, y: 0, width: 100, height: 80, image: 'data:a' } });
    expect(await screen.findByTestId('compare-image')).toHaveAttribute('src', 'data:a');
    // A frame that is not in the result cannot be compared.
    fireEvent.click(screen.getAllByTitle('b.tif')[0]!);
    expect(options()).toEqual(['Weighted']);
  });

  describe('projects', () => {
    const projectOf = (paths: string[], selected = 0) => ({
      frames: paths.map((path) => ({ path, included: path !== '/s/b.tif' })),
      fusion: { preset: null, method: 'weighted' as const },
      selected,
    });
    const framesFor = (paths: string[]) => FRAMES.filter((f) => paths.includes(f.path));

    it('restores the last session after a crash', async () => {
      const ctx = setup({
        recovery: {
          path: '/p/Bee.stackwerk',
          project: projectOf(['/s/a.tif', '/s/c.tif', '/s/gone.tif'], 1),
          missing: ['/s/gone.tif'],
        },
      });
      const dialog = await screen.findByTestId('recovery');
      await waitFor(() => {
        expect(dialog).toHaveAttribute('open');
      });
      expect(dialog).toHaveTextContent('3 frames');
      fireEvent.click(screen.getByTestId('recovery-restore'));
      await waitFor(() => {
        expect(ctx.last()).toMatchObject({
          method: 'stack.import',
          params: { paths: ['/s/a.tif', '/s/c.tif'] },
        });
      });
      ctx.reply({ type: 'result', result: { frames: framesFor(['/s/a.tif', '/s/c.tif']) } });
      expect(await screen.findByTestId('banner')).toHaveTextContent(
        'Missing frames were left out: gone.tif',
      );
      expect(screen.getByTestId('viewer-caption')).toHaveTextContent('Frame 2 · c.tif');
      expect(screen.getByRole('radio', { name: /Weighted/ })).toBeChecked();
      // Restored work is unsaved: it is kept as a recovery copy again.
      await waitFor(() => {
        expect(ctx.fake.api.project.setState).toHaveBeenLastCalledWith({
          name: 'Bee',
          dirty: true,
        });
      });
      await waitFor(
        () => {
          expect(ctx.fake.api.project.autosave).toHaveBeenLastCalledWith({
            path: '/p/Bee.stackwerk',
            project: expect.objectContaining({ selected: 1 }) as unknown,
          });
        },
        { timeout: 3000 },
      );
    });

    it('discards the last session', async () => {
      const ctx = setup({
        recovery: { path: null, project: projectOf(['/s/a.tif']), missing: [] },
      });
      fireEvent.click(await screen.findByTestId('recovery-discard'));
      expect(ctx.fake.api.project.autosave).toHaveBeenCalledWith(null);
      expect(screen.getByTestId('recovery')).not.toHaveAttribute('open');
    });

    it('keeps no recovery copy without unsaved work', async () => {
      const ctx = setup();
      await waitFor(
        () => {
          expect(ctx.fake.api.project.autosave).toHaveBeenCalledWith(null);
        },
        { timeout: 3000 },
      );
    });

    it('saves, opens and asks before unsaved work is lost', async () => {
      const ctx = await imported();
      const { api } = ctx.fake;
      await waitFor(() => {
        expect(api.project.setState).toHaveBeenLastCalledWith({ name: null, dirty: true });
      });
      // Save a new project: Save As; cancelled first.
      act(() => {
        ctx.fake.menu('saveProject');
      });
      await waitFor(() => {
        expect(api.project.save).toHaveBeenCalledWith(expect.anything(), null);
      });
      vi.mocked(api.project.save).mockResolvedValueOnce('/p/Bee.stackwerk');
      act(() => {
        ctx.fake.menu('saveProjectAs');
      });
      expect(await screen.findByTestId('banner')).toHaveTextContent(
        'Saved project /p/Bee.stackwerk',
      );
      await waitFor(() => {
        expect(api.project.setState).toHaveBeenLastCalledWith({ name: 'Bee', dirty: false });
      });
      // Saving again uses the same file.
      act(() => {
        ctx.fake.menu('saveProject');
      });
      await waitFor(() => {
        expect(api.project.save).toHaveBeenLastCalledWith(
          expect.objectContaining({ selected: 0 }),
          '/p/Bee.stackwerk',
        );
      });

      // Opening: cancelled, failing, then a project.
      act(() => {
        ctx.fake.menu('openProject');
      });
      await waitFor(() => {
        expect(api.project.open).toHaveBeenCalledWith(undefined);
      });
      vi.mocked(api.project.open).mockRejectedValueOnce(new Error('not a project'));
      act(() => {
        ctx.fake.openPath('/p/Broken.stackwerk');
      });
      expect(await screen.findByText(/could not be opened: not a project/)).toBeInTheDocument();
      vi.mocked(api.project.open).mockRejectedValueOnce('odd');
      act(() => {
        ctx.fake.openPath('/p/Odd.stackwerk');
      });
      expect(await screen.findByText(/could not be opened: odd/)).toBeInTheDocument();
      vi.mocked(api.project.open).mockResolvedValueOnce({
        path: '/p/Moss.stackwerk',
        project: projectOf(['/s/c.tif', '/s/b.tif']),
        missing: [],
      });
      act(() => {
        ctx.fake.openPath('/p/Moss.stackwerk');
      });
      await waitFor(() => {
        expect(ctx.last()).toMatchObject({
          method: 'stack.import',
          params: { paths: ['/s/c.tif', '/s/b.tif'] },
        });
      });
      ctx.reply({ type: 'result', result: { frames: framesFor(['/s/b.tif', '/s/c.tif']) } });
      await waitFor(() => {
        expect(api.project.setState).toHaveBeenLastCalledWith({ name: 'Moss', dirty: false });
      });
      expect(screen.getByTestId('frame-count')).toHaveTextContent('1 of 2 included');

      // Changes: each command asks first.
      fireEvent.click(screen.getByLabelText('Include b.tif'));
      vi.mocked(api.project.confirmDiscard).mockResolvedValueOnce('cancel');
      act(() => {
        ctx.fake.menu('newProject');
      });
      await waitFor(() => {
        expect(api.project.confirmDiscard).toHaveBeenLastCalledWith('Moss');
      });
      expect(screen.getByTestId('filmstrip')).toBeInTheDocument();
      // Save first, but the save is cancelled: nothing is replaced.
      vi.mocked(api.project.confirmDiscard).mockResolvedValueOnce('save');
      vi.mocked(api.project.save).mockResolvedValueOnce(null);
      act(() => {
        ctx.fake.menu('openProject');
      });
      await waitFor(() => {
        expect(api.project.save).toHaveBeenLastCalledWith(expect.anything(), '/p/Moss.stackwerk');
      });
      expect(api.project.open).toHaveBeenCalledTimes(4);
      // Closing, but not now.
      vi.mocked(api.project.confirmDiscard).mockResolvedValueOnce('cancel');
      act(() => {
        ctx.fake.menu('close');
      });
      await waitFor(() => {
        expect(api.project.confirmDiscard).toHaveBeenCalledTimes(3);
      });
      expect(api.project.close).not.toHaveBeenCalled();
      // Save first, then close the window.
      vi.mocked(api.project.confirmDiscard).mockResolvedValueOnce('save');
      act(() => {
        ctx.fake.menu('close');
      });
      await waitFor(() => {
        expect(api.project.close).toHaveBeenCalled();
      });
      // A new project after discarding the changes.
      fireEvent.click(screen.getByLabelText('Include b.tif'));
      act(() => {
        ctx.fake.menu('newProject');
      });
      expect(await screen.findByTestId('welcome')).toBeInTheDocument();
      await waitFor(() => {
        expect(api.project.setState).toHaveBeenLastCalledWith({ name: null, dirty: false });
      });
      // Other menu actions are not about projects.
      act(() => {
        ctx.fake.menu('about');
      });
    });

    it('opens projects from the start screen', async () => {
      const ctx = setup({}, { recentProjects: ['/p/Bee.stackwerk', '/p/Moss.stackwerk'] });
      expect(screen.getByTestId('recent-projects')).toHaveTextContent('BeeMoss');
      fireEvent.click(screen.getByText('Moss'));
      await waitFor(() => {
        expect(ctx.fake.api.project.open).toHaveBeenCalledWith('/p/Moss.stackwerk');
      });
      fireEvent.click(screen.getByTestId('open-project'));
      await waitFor(() => {
        expect(ctx.fake.api.project.open).toHaveBeenLastCalledWith(undefined);
      });
    });
  });

  it('runs commands from shortcuts and the command palette', async () => {
    const ctx = await imported();
    const key = (k: string, modifiers: { ctrlKey?: boolean; shiftKey?: boolean } = {}) => {
      fireEvent.keyDown(document.body, { key: k, ...modifiers });
    };
    // Nothing to export yet; an unknown key or a modifier alone does nothing.
    key('e', { ctrlKey: true });
    key('q');
    key('Shift', { shiftKey: true });
    expect(screen.getByTestId('export-dialog')).not.toHaveAttribute('open');
    key('.');
    expect(screen.getAllByTitle('b.tif')[0]).toHaveAttribute('aria-current', 'true');
    key(',');
    expect(screen.getAllByTitle('a.tif')[0]).toHaveAttribute('aria-current', 'true');
    key('x');
    expect(screen.getByTestId('frame-count')).toHaveTextContent('2 of 3 included');
    key('x');
    key('i', { ctrlKey: true });
    key('I', { ctrlKey: true, shiftKey: true });
    await waitFor(() => {
      expect(ctx.fake.api.files.open.mock.calls).toEqual([['folder'], ['files'], ['folder']]);
    });
    key('F1');
    expect(ctx.fake.api.app.openExternal).toHaveBeenCalledWith(LINKS.documentation);

    // Render with the keyboard, cancel with Escape, then render every method.
    key('Enter', { ctrlKey: true });
    expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'pyramid' });
    key('Escape');
    expect(ctx.port.sent.at(-1)).toEqual({
      type: 'job.cancel',
      job: ctx.lastOf('stack.render').job,
    });
    ctx.reply({ type: 'error', error: { code: 'cancelled', message: 'cancelled' } });
    await waitFor(() => {
      expect(screen.getByTestId('render')).toBeEnabled();
    });
    key('Enter', { ctrlKey: true, shiftKey: true });
    const reply = (method: string, id: number, kept: number[]) => {
      ctx.reply(
        {
          type: 'result',
          result: {
            width: 100,
            height: 80,
            method,
            preview: `data:${method}`,
            id,
            kept,
            frames: [],
          },
        },
        ctx.lastOf('stack.render').job,
      );
    };
    reply('pyramid', 1, []);
    await waitFor(() => {
      expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'depthmap' });
    });
    reply('depthmap', 2, [1]);
    await waitFor(() => {
      expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'weighted' });
    });
    reply('weighted', 3, [1, 2]);
    await waitFor(() => {
      expect(screen.getAllByTestId('result-entry')).toHaveLength(3);
    });
    // Results: previous and next.
    key(']');
    key('[');
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:depthmap');
    key('[');
    key('[');
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:pyramid');
    key(']');
    key(']');
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:weighted');

    // The viewer: zoom, loupe, contributions, clipping, compare.
    key('1');
    expect(screen.getByTestId('zoom')).toHaveTextContent('100 %');
    key('=');
    expect(screen.getByTestId('zoom')).toHaveTextContent('125 %');
    key('-');
    key('f');
    expect(screen.getByTestId('zoom')).toHaveTextContent('100 %');
    key('l');
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'true');
    key('c');
    expect(screen.getByTestId('contributions')).toHaveAttribute('aria-pressed', 'true');
    key('h');
    expect(screen.getByTestId('clipping')).toBeChecked();
    key('v');
    expect(screen.getByTestId('compare')).toHaveValue('split');
    // Comparing turns the loupe off.
    key('l');
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'false');
    key('v');
    key('v');
    expect(screen.getByTestId('compare')).toHaveValue('off');
    key('e', { ctrlKey: true });
    expect(screen.getByTestId('export-dialog')).toHaveAttribute('open');
    // With a dialog open, shortcuts rest.
    key('l');
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(within(screen.getByTestId('export-dialog')).getByText('Cancel'));

    // Not while typing, and not when a control used the key.
    fireEvent.keyDown(screen.getByTestId('preset'), { key: 'l' });
    const used = new KeyboardEvent('keydown', { key: 'l', bubbles: true, cancelable: true });
    used.preventDefault();
    document.body.dispatchEvent(used);
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'true');

    // The palette finds every command.
    key('k', { ctrlKey: true });
    const search = await screen.findByTestId('palette-search');
    expect(screen.getByTestId('palette')).toHaveAttribute('open');
    fireEvent.change(search, { target: { value: 'settings' } });
    fireEvent.keyDown(search, { key: 'Enter' });
    expect(ctx.onDialog).toHaveBeenCalledWith('settings');
    for (const [query, check] of [
      ['about', () => ctx.onDialog.mock.calls.at(-1)?.[0] === 'about'],
      ['pre-release', () => ctx.onDialog.mock.calls.at(-1)?.[0] === 'disclaimer'],
      ['save project as', () => vi.mocked(ctx.fake.api.project.save).mock.calls.length === 1],
      ['save project', () => vi.mocked(ctx.fake.api.project.save).mock.calls.length === 2],
      ['open project', () => vi.mocked(ctx.fake.api.project.open).mock.calls.length === 1],
      ['zoom out', () => screen.getByTestId('zoom').textContent === '80 %'],
      ['new project', () => screen.queryByTestId('welcome') !== null],
      ['open files', () => ctx.fake.api.files.open.mock.calls.length === 4],
    ] as const) {
      key('k', { ctrlKey: true });
      const box = await screen.findByTestId('palette-search');
      fireEvent.change(box, { target: { value: query } });
      fireEvent.keyDown(box, { key: 'Enter' });
      await waitFor(() => {
        expect(check(), query).toBe(true);
      });
    }
  });

  it('opens the documentation from the inline help', async () => {
    const ctx = await imported();
    const method = screen.getByText('Method').closest('legend')!;
    fireEvent.click(within(method).getByTestId('help-tip'));
    fireEvent.click(within(method).getByText('Learn more'));
    expect(ctx.fake.api.app.openExternal).toHaveBeenCalledWith(
      `${LINKS.documentation}guide/stacking#_3-choose-a-method`,
    );
  });

  it('uses the shortcuts from the settings', async () => {
    await imported(['/s'], { shortcuts: { nextFrame: 'N', previousFrame: null } });
    fireEvent.keyDown(document.body, { key: '.' });
    fireEvent.keyDown(document.body, { key: 'n' });
    expect(screen.getAllByTitle('b.tif')[0]).toHaveAttribute('aria-current', 'true');
    fireEvent.keyDown(document.body, { key: ',' });
    expect(screen.getAllByTitle('b.tif')[0]).toHaveAttribute('aria-current', 'true');
  });

  it('offers context menus for frames, the image and results', async () => {
    const ctx = await imported();
    const menuItem = (name: string) => within(screen.getByTestId('context-menu')).getByText(name);
    // A frame: from the mouse and from the keyboard.
    fireEvent.contextMenu(screen.getAllByTitle('a.tif')[0]!, { clientX: 20, clientY: 30 });
    expect(menuItem('Move up').closest('button')).toBeDisabled();
    expect(menuItem('Compare the result with this frame').closest('button')).toBeDisabled();
    fireEvent.click(menuItem('Leave out of the stack'));
    expect(screen.queryByTestId('context-menu')).toBeNull();
    expect(screen.getByTestId('frame-count')).toHaveTextContent('2 of 3 included');
    fireEvent.keyDown(screen.getAllByTitle('a.tif')[0]!, { key: 'ContextMenu' });
    fireEvent.click(menuItem('Include in the stack'));
    fireEvent.keyDown(screen.getAllByTitle('a.tif')[0]!, { key: 'Enter' });
    expect(screen.queryByTestId('context-menu')).toBeNull();
    fireEvent.contextMenu(screen.getAllByTitle('a.tif')[0]!);
    fireEvent.click(menuItem('Move down'));
    expect(screen.getAllByTestId('frame')[1]).toHaveTextContent('a.tif');
    fireEvent.contextMenu(screen.getAllByTitle('a.tif')[0]!);
    fireEvent.click(menuItem('Move up'));
    expect(screen.getAllByTestId('frame')[0]).toHaveTextContent('a.tif');

    // Two results to compare.
    const reply = (method: string, id: number, kept: number[]) => {
      ctx.reply(
        {
          type: 'result',
          result: {
            width: 100,
            height: 80,
            method,
            preview: `data:${method}`,
            id,
            kept,
            frames: [],
          },
        },
        ctx.lastOf('stack.render').job,
      );
    };
    fireEvent.click(screen.getByTestId('render'));
    reply('pyramid', 1, []);
    await screen.findByText('Result · 100 × 80 px');
    fireEvent.click(screen.getByRole('radio', { name: /Weighted/ }));
    // No quick preview: the full render follows.
    await waitFor(() => {
      expect(ctx.lastOf('stack.preview')).toBeDefined();
    });
    ctx.reply(
      { type: 'error', error: { code: 'invalidRequest', message: 'none' } },
      ctx.lastOf('stack.preview').job,
    );
    await waitFor(() => {
      expect(ctx.lastOf('stack.render').params).toMatchObject({ method: 'weighted' });
    });
    reply('weighted', 2, [1]);
    await waitFor(() => {
      expect(screen.getAllByTestId('result-entry')).toHaveLength(2);
    });

    // The image: viewer commands.
    fireEvent.contextMenu(screen.getByTestId('viewer-canvas'), { clientX: 400, clientY: 300 });
    fireEvent.click(menuItem('Loupe on or off'));
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'true');
    // A frame of the result: compared at once.
    fireEvent.contextMenu(screen.getAllByTitle('c.tif')[0]!);
    fireEvent.click(menuItem('Compare the result with this frame'));
    await waitFor(() => {
      expect(screen.getByTestId('compare')).toHaveValue('split');
    });
    expect(screen.getByTestId('compare-with')).toHaveValue('frame:/s/c.tif');
    // A result: compare, show, remove.
    const older = screen.getAllByTestId('result-entry')[1]!;
    fireEvent.keyDown(older, { key: 'F10', shiftKey: true });
    fireEvent.click(menuItem('Compare with the shown result'));
    expect(screen.getByTestId('compare-with')).toHaveValue('result:1');
    fireEvent.keyDown(older, { key: 'a' });
    fireEvent.contextMenu(older);
    fireEvent.click(menuItem('Show'));
    expect(older).toHaveAttribute('aria-pressed', 'true');
    fireEvent.contextMenu(screen.getAllByTestId('result-entry')[0]!);
    fireEvent.click(menuItem('Remove'));
    await waitFor(() => {
      expect(ctx.last()).toMatchObject({ method: 'result.forget', params: { ids: [2] } });
    });
  });
});
