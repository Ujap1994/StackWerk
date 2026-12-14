// @vitest-environment jsdom
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { fakeApi, fakeTarget, FakePort } from '../../../../test/fake-renderer';
import { EngineClient } from '../engine-client';
import { createI18n } from '../i18n';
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
  render(
    <I18nextProvider i18n={createI18n()}>
      <Workspace
        api={fake.api}
        client={client}
        settings={{ ...DEFAULT_SETTINGS, ...settings }}
        welcome={(actions) => <div data-testid="welcome">{actions}</div>}
      />
    </I18nextProvider>,
  );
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
  return { fake, port, jobs, last, lastOf, reply };
}

const FRAMES = ['a.tif', 'b.tif', 'c.tif'].map((name) => ({
  path: `/s/${name}`,
  name,
  width: 120,
  height: 80,
  format: 'TIFF',
  focusDistance: null,
  thumbnail: 'data:image/jpeg;base64,AA',
}));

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
    expect(screen.getByTestId('welcome')).toBeInTheDocument();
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
    expect(screen.getByLabelText(/Depth Map/)).toBeChecked();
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

    fireEvent.click(screen.getByLabelText(/Weighted/));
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
      result: { width: 100, height: 80, method, preview, frames: [{ index: 2, flags: ['Jump'] }] },
    });
    ctx.reply(full('pyramid', 'data:full'));
    await screen.findByTestId('flagged');
    expect(screen.queryByTestId('preview-note')).toBeNull();

    // Choosing the shown setting again does nothing.
    fireEvent.change(screen.getByTestId('preset'), { target: { value: 'insects' } });
    expect(ctx.jobs().filter((j) => j.method === 'stack.preview')).toHaveLength(0);

    // A new method: a preview first, then the full render.
    fireEvent.click(screen.getByLabelText(/Weighted/));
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
    fireEvent.click(screen.getByLabelText(/Depth Map/));
    expect(ctx.port.sent).toContainEqual({ type: 'job.cancel', job: running });
    const stale = ctx.last().job;
    fireEvent.click(screen.getByLabelText(/Pyramid/));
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
    fireEvent.click(screen.getByLabelText(/Weighted/));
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
    expect(screen.getByLabelText(/Weighted/)).toBeChecked();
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
      result: { width: 100, height: 80, method: 'pyramid', preview: 'data:p', frames: [] },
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
      result: { width: 100, height: 80, method: 'depthmap', preview: 'data:p', frames: [] },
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
      result: { width: 4000, height: 3000, method: 'pyramid', preview: 'data:p', frames: [] },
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
});
