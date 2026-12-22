import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import WorkspaceSettings from './WorkspaceSettings.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }));

describe('WorkspaceSettings', () => {
  beforeEach(() => {
    localStorage.clear();
    vi.mocked(save).mockReset();
    vi.mocked(invoke).mockReset().mockImplementation(async (_command, payload) => (payload as { layout?: unknown; bindings?: unknown }).layout ?? (payload as { bindings?: unknown }).bindings);
  });

  it('renders workspace editor and recent workspace section', () => {
    render(WorkspaceSettings);
    expect(screen.getByText('Workspace layout')).toBeTruthy();
    expect(screen.getByText('Recent workspaces')).toBeTruthy();
  });

  it.each(['Name', 'Left panel', 'Right panel', 'UI scale', 'Collapsed sections'])('labels %s workspace field', (name) => {
    render(WorkspaceSettings); expect(screen.getByText(name)).toBeTruthy();
  });

  it('has keyboard-accessible high contrast control', () => {
    render(WorkspaceSettings); expect(screen.getByRole('checkbox', { name: /High contrast/ })).toBeTruthy();
  });

  it('renders all default configurable shortcuts', () => {
    render(WorkspaceSettings); expect(screen.getAllByLabelText(/shortcut$/)).toHaveLength(10);
  });

  it.each(['Open image', 'Export image', 'Undo', 'Redo', 'Compare', 'Zoom in', 'Zoom out', 'Pixel inspector', 'Crop', 'Straighten'])('renders %s shortcut', (action) => {
    render(WorkspaceSettings); expect(screen.getByLabelText(`${action} shortcut`)).toBeTruthy();
  });

  it('detects edited shortcut conflict', async () => {
    render(WorkspaceSettings);
    const open = screen.getByLabelText('Open image shortcut');
    const save = screen.getByLabelText('Export image shortcut');
    await fireEvent.input(save, { target: { value: (open as HTMLInputElement).value } });
    expect(screen.getByText(/both use/)).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Save shortcuts' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('saves a validated workspace locally', async () => {
    render(WorkspaceSettings);
    await fireEvent.click(screen.getByRole('button', { name: 'Save current workspace' }));
    expect(localStorage.getItem('photoforge.workspaces.v1')).toContain('Professional Editing');
  });

  async function pressExport(path: string | null) {
    vi.mocked(save).mockResolvedValueOnce(path);
    render(WorkspaceSettings);
    await fireEvent.click(screen.getByRole('button', { name: 'Export layouts & shortcuts' }));
    await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
  }

  it('exports the settings to the file chosen in the Save dialog, and says where', async () => {
    const path = String.raw`C:\out\settings.json`;
    vi.mocked(invoke).mockResolvedValueOnce(path);
    await pressExport(path);
    expect(vi.mocked(save).mock.calls[0][0]).toMatchObject({
      defaultPath: 'photoforge-workspace-settings.json',
      filters: [{ extensions: ['json'] }]
    });
    expect(await screen.findByText(`Layouts and shortcuts exported to ${path}`)).toBeTruthy();
    const [command, args] = vi.mocked(invoke).mock.calls[0] as [string, { path: string; text: string }];
    expect(command).toBe('export_workspace_settings');
    expect(args.path).toBe(path);
    expect(JSON.parse(args.text)).toMatchObject({ schemaVersion: 1, layouts: [] });
    expect(JSON.parse(args.text).shortcuts).toHaveLength(10);
  });

  it('writes nothing when the Save dialog is cancelled', async () => {
    await pressExport(null);
    expect(invoke).not.toHaveBeenCalled();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('shows why an export failed', async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ code: 'settings_export', message: 'The settings could not be exported: the folder does not exist' });
    await pressExport(String.raw`C:\gone\settings.json`);
    expect((await screen.findByRole('alert')).textContent).toContain('the folder does not exist');
  });

  it('supports settings import and export', () => {
    render(WorkspaceSettings);
    expect(screen.getByRole('button', { name: 'Export layouts & shortcuts' })).toBeTruthy();
    expect(screen.getByText('Import settings')).toBeTruthy();
  });
});
