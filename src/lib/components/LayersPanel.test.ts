import { cleanup, createEvent, fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import LayersPanel from './LayersPanel.svelte';
import {
  createAdjustmentLayer,
  createDocument,
  createGroupLayer,
  createPixelLayer
} from '../layers/tree';
import type { Layer, LayerDocument, LayerMask } from '../layers/types';

function pixel(name: string, pixelId = `px${name}`): Layer {
  return createPixelLayer(name, pixelId, 16, 16);
}

function mask(): LayerMask {
  return {
    snapshot: {
      version: 1,
      width: 1,
      height: 1,
      encoding: 'base64_u8',
      data: '/w',
      checksum: 'fnv1a64:0123456789abcdef'
    },
    enabled: true,
    inverted: false
  };
}

/**
 * jsdom has no PointerEvent, so `button`, `clientY` and the rest would be silently dropped
 * by `fireEvent.pointerDown`. A MouseEvent carries them, with the pointer fields added.
 */
async function pointer(
  type: 'pointerdown' | 'pointermove' | 'pointerup' | 'pointercancel',
  element: Element | Window,
  { x = 10, y = 0, button = 0, buttons = type === 'pointerup' ? 0 : 1, pointerType = 'mouse' } = {}
) {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, button, buttons });
  Object.defineProperties(event, { pointerId: { value: 1 }, pointerType: { value: pointerType } });
  return fireEvent(element, event);
}

/** jsdom lays nothing out, so the test says which element the pointer is over. */
function under(element: Element | null) {
  window.document.elementFromPoint = () => element;
}

/** Presses on one row, carries it to a height within another, and stops there. */
async function carry(source: Element, target: Element, y: number) {
  await pointer('pointerdown', source, { y: 200 });
  under(target);
  await pointer('pointermove', target, { y });
}

async function drag(source: Element, target: Element, y: number) {
  await carry(source, target, y);
  await pointer('pointerup', target, { y });
}

/** Gives a row a predictable 40px box so the drop bands are deterministic. */
function stubBounds(element: Element) {
  element.getBoundingClientRect = () =>
    ({ top: 0, height: 40, left: 0, right: 100, bottom: 40, width: 100, x: 0, y: 0 }) as DOMRect;
}

function props(document: LayerDocument) {
  return {
    document,
    thumbnails: {} as Record<string, string>,
    editTarget: 'layer' as const,
    adjustmentTarget: 'document' as const,
    disabled: false,
    busy: false,
    hasSelection: false,
    selectedIds: [] as string[],
    onselect: vi.fn(),
    ontoggle: vi.fn(),
    onrename: vi.fn(),
    onopacity: vi.fn(),
    onblend: vi.fn(),
    onreorder: vi.fn(),
    oncreate: vi.fn(),
    onaction: vi.fn(),
    ontargetchange: vi.fn(),
    onadjustmenttargetchange: vi.fn()
  };
}

function selectedDocument(): { document: LayerDocument; background: Layer; top: Layer } {
  const background = pixel('Background');
  const top = pixel('Sky');
  const document = { ...createDocument(16, 16, [background, top]), activeLayerId: top.id };
  return { document, background, top };
}

describe('LayersPanel', () => {
  it('renders the stack top layer first with a layer count', () => {
    const { document } = selectedDocument();
    render(LayersPanel, { props: props(document) });
    const items = screen.getAllByRole('treeitem');
    expect(within(items[0]).getByText('Sky')).toBeTruthy();
    expect(within(items[1]).getByText('Background')).toBeTruthy();
    expect(screen.getByText('2 layers')).toBeTruthy();
  });

  it('counts every layer in the document, not the rows on screen', () => {
    // Found in real-browser testing: collapsing a group hid its children and the
    // header dropped from "6 layers" to "3 layers", because the count came from
    // the visible rows rather than from the document.
    const group = createGroupLayer('Group', [pixel('Child'), pixel('Other')]);
    const expanded = createDocument(16, 16, [pixel('Base'), group]);
    render(LayersPanel, { props: props(expanded) });
    expect(screen.getByText('4 layers')).toBeTruthy();
    expect(screen.getAllByRole('treeitem')).toHaveLength(4);
    cleanup();

    const collapsed = createDocument(16, 16, [pixel('Base'), { ...group, collapsed: true }]);
    render(LayersPanel, { props: props(collapsed) });
    // Two rows are visible, but the document still holds four layers.
    expect(screen.getAllByRole('treeitem')).toHaveLength(2);
    expect(screen.getByText('4 layers')).toBeTruthy();
  });

  it('focuses the rename field as soon as it opens', async () => {
    // Found in real-browser testing: the field rendered unfocused, so typing
    // straight after pressing Rename went nowhere and Enter never reached it.
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Rename layer' }));
    const field = screen.getByLabelText(`Rename ${top.name}`) as HTMLInputElement;
    expect(window.document.activeElement).toBe(field);
  });

  /**
   * The real-browser pass could confirm the focus but not the selection,
   * because typing under automation collapses the caret before it can be read.
   * The selection is set on the animation frame after the field opens, so
   * flushing one frame here settles it deterministically.
   */
  it('selects the whole existing name so typing replaces it', async () => {
    const { document, top } = selectedDocument();
    render(LayersPanel, { props: props(document) });
    const selectSpy = vi.spyOn(HTMLInputElement.prototype, 'select');
    await fireEvent.click(screen.getByRole('button', { name: 'Rename layer' }));
    const field = screen.getByLabelText(`Rename ${top.name}`) as HTMLInputElement;
    await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));

    expect(selectSpy).toHaveBeenCalled();
    expect(field.value).toBe(top.name);
    expect(field.selectionStart).toBe(0);
    expect(field.selectionEnd).toBe(top.name.length);
    selectSpy.mockRestore();
  });

  it('replaces rather than appends when the selected name is typed over', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Rename layer' }));
    const field = screen.getByLabelText(`Rename ${top.name}`) as HTMLInputElement;
    await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));
    // What a browser does to a fully selected field when the next key arrives.
    field.setRangeText('Clouds', field.selectionStart ?? 0, field.selectionEnd ?? 0, 'end');
    await fireEvent.input(field);
    await fireEvent.keyDown(field, { key: 'Enter' });
    expect(value.onrename).toHaveBeenCalledWith(top.id, 'Clouds');
  });

  it('shows an empty state when there are no layers', () => {
    render(LayersPanel, { props: props(createDocument(16, 16, [])) });
    expect(screen.getByText(/No layers yet/)).toBeTruthy();
  });

  it('selects a layer when its row is clicked', async () => {
    const { document, background } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Select Background' }));
    expect(value.onselect).toHaveBeenCalledWith(background.id, false);
  });

  it('reports an additive click so several layers can be selected', async () => {
    const { document, background } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    const row = screen.getByRole('button', { name: 'Select Background' });

    await fireEvent.click(row, { ctrlKey: true });
    expect(value.onselect).toHaveBeenLastCalledWith(background.id, true);
    await fireEvent.click(row, { shiftKey: true });
    expect(value.onselect).toHaveBeenLastCalledWith(background.id, true);
    await fireEvent.click(row, { metaKey: true });
    expect(value.onselect).toHaveBeenLastCalledWith(background.id, true);
  });

  it('marks every selected layer while keeping one active', () => {
    const { document, background, top } = selectedDocument();
    const value = { ...props(document), selectedIds: [top.id, background.id] };
    render(LayersPanel, { props: value });
    const items = screen.getAllByRole('treeitem');
    expect(items.every((item) => item.getAttribute('aria-selected') === 'true')).toBe(true);
    // Exactly one row is the active one.
    expect(items.filter((item) => item.className.includes('active'))).toHaveLength(1);
    expect(screen.getByText(/2 selected/)).toBeTruthy();
  });

  it('offers to group the whole selection when more than one layer is chosen', async () => {
    const { document, background, top } = selectedDocument();
    const value = { ...props(document), selectedIds: [top.id, background.id] };
    render(LayersPanel, { props: value });
    const button = screen.getByRole('button', { name: 'Group 2' });
    await fireEvent.click(button);
    expect(value.onaction).toHaveBeenCalledWith('group', top.id);
  });

  it('still allows grouping when a group is the only selected layer', () => {
    const group = createGroupLayer('Group', [pixel('Child')]);
    const document = { ...createDocument(16, 16, [group]), activeLayerId: group.id };
    render(LayersPanel, { props: props(document) });
    // A lone group cannot be grouped into itself.
    expect((screen.getByRole('button', { name: 'Group' }) as HTMLButtonElement).disabled).toBe(
      true
    );
  });

  it('marks the selected layer for assistive technology', () => {
    const { document, top } = selectedDocument();
    render(LayersPanel, { props: props(document) });
    const items = screen.getAllByRole('treeitem');
    expect(items[0].getAttribute('aria-selected')).toBe('true');
    expect(items[1].getAttribute('aria-selected')).toBe('false');
    expect(items[0].getAttribute('data-layer-id')).toBe(top.id);
  });

  it('toggles visibility and lock state', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Hide Sky' }));
    expect(value.ontoggle).toHaveBeenCalledWith(top.id, 'visible');
    await fireEvent.click(screen.getByRole('button', { name: 'Lock Sky' }));
    expect(value.ontoggle).toHaveBeenCalledWith(top.id, 'locked');
  });

  it('dims hidden layers', () => {
    const hidden = { ...pixel('Hidden'), visible: false };
    const document = createDocument(16, 16, [hidden]);
    render(LayersPanel, { props: props(document) });
    expect(screen.getAllByRole('treeitem')[0].className).toContain('dimmed');
  });

  it('expands and collapses a group and indents its children', async () => {
    const child = pixel('Child');
    const group = createGroupLayer('Group', [child]);
    const document = createDocument(16, 16, [group]);
    const value = props(document);
    render(LayersPanel, { props: value });

    const items = screen.getAllByRole('treeitem');
    expect(items).toHaveLength(2);
    expect(items[0].getAttribute('aria-expanded')).toBe('true');
    expect(items[1].getAttribute('aria-level')).toBe('2');

    await fireEvent.click(screen.getByRole('button', { name: 'Collapse Group' }));
    expect(value.ontoggle).toHaveBeenCalledWith(group.id, 'collapsed');
  });

  it('hides the children of a collapsed group', () => {
    const group = { ...createGroupLayer('Group', [pixel('Child')]), collapsed: true };
    render(LayersPanel, { props: props(createDocument(16, 16, [group])) });
    expect(screen.getAllByRole('treeitem')).toHaveLength(1);
    expect(screen.getAllByRole('treeitem')[0].getAttribute('aria-expanded')).toBe('false');
  });

  it('renders a thumbnail when one is available and an icon otherwise', () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    value.thumbnails = { [top.id]: 'data:image/png;base64,AAAA' };
    const { container } = render(LayersPanel, { props: value });
    expect(container.querySelectorAll('.thumbnail img')).toHaveLength(1);
    expect(container.querySelectorAll('.thumbnail em')).toHaveLength(1);
  });

  it('shows a mask thumbnail only for layers that have a mask', () => {
    const masked = { ...pixel('Masked'), mask: mask() };
    const document = createDocument(16, 16, [pixel('Plain'), masked]);
    const { container } = render(LayersPanel, { props: props(document) });
    expect(container.querySelectorAll('.mask-cell')).toHaveLength(1);
  });

  it('changes opacity and blend mode for the selected layer', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });

    const opacity = screen.getByLabelText('Opacity') as HTMLInputElement;
    await fireEvent.input(opacity, { target: { value: '40' } });
    expect(value.onopacity).toHaveBeenCalledWith(top.id, 0.4);

    await fireEvent.change(screen.getByLabelText('Blend'), { target: { value: 'multiply' } });
    expect(value.onblend).toHaveBeenCalledWith(top.id, 'multiply');
  });

  it('offers every documented blend mode', () => {
    const { document } = selectedDocument();
    render(LayersPanel, { props: props(document) });
    const options = within(screen.getByLabelText('Blend') as HTMLSelectElement).getAllByRole(
      'option'
    );
    expect(options).toHaveLength(26);
    const labels = options.map((option) => option.textContent?.trim());
    for (const expected of ['Normal', 'Multiply', 'Screen', 'Overlay', 'Luminosity', 'Linear Burn', 'Vivid Light', 'Divide']) {
      expect(labels).toContain(expected);
    }
  });

  it('disables the property controls for a locked layer', () => {
    const locked = { ...pixel('Locked'), locked: true };
    const document = { ...createDocument(16, 16, [locked]), activeLayerId: locked.id };
    render(LayersPanel, { props: props(document) });
    expect((screen.getByLabelText('Opacity') as HTMLInputElement).disabled).toBe(true);
    expect((screen.getByLabelText('Blend') as HTMLSelectElement).disabled).toBe(true);
  });

  it('renames a layer when the rename field is confirmed', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Rename layer' }));
    const field = screen.getByLabelText('Rename Sky') as HTMLInputElement;
    await fireEvent.input(field, { target: { value: 'Clouds' } });
    await fireEvent.keyDown(field, { key: 'Enter' });
    expect(value.onrename).toHaveBeenCalledWith(top.id, 'Clouds');
  });

  it('abandons a rename on Escape', async () => {
    const { document } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Rename layer' }));
    const field = screen.getByLabelText('Rename Sky') as HTMLInputElement;
    await fireEvent.input(field, { target: { value: 'Discarded' } });
    await fireEvent.keyDown(field, { key: 'Escape' });
    expect(value.onrename).not.toHaveBeenCalled();
  });

  it('creates layers, groups, adjustment layers, and imports', async () => {
    const { document } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    for (const [label, kind] of [
      ['New pixel layer', 'pixel'],
      ['New group', 'group'],
      ['New adjustment layer', 'adjustment'],
      ['Place image as layer', 'import']
    ] as const) {
      await fireEvent.click(screen.getByRole('button', { name: label }));
      expect(value.oncreate).toHaveBeenCalledWith(kind);
    }
  });

  it('raises duplicate and delete actions for the selected layer', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Duplicate layer' }));
    expect(value.onaction).toHaveBeenCalledWith('duplicate', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Delete layer' }));
    expect(value.onaction).toHaveBeenCalledWith('delete', top.id);
  });

  it('reorders with the move buttons using stack indices', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    // The selected layer is on top at stack index 1, so it can only move down.
    expect((screen.getByRole('button', { name: 'Move layer up' }) as HTMLButtonElement).disabled).toBe(
      true
    );
    await fireEvent.click(screen.getByRole('button', { name: 'Move layer down' }));
    expect(value.onreorder).toHaveBeenCalledWith(top.id, null, 0);
  });

  describe('reordering with the pointer', () => {
    const row = (layer: Layer) => screen.getByTestId(`layer-row-${layer.id}`);

    function mounted() {
      const fixture = selectedDocument();
      const value = props(fixture.document);
      const view = render(LayersPanel, { props: value });
      stubBounds(row(fixture.background));
      stubBounds(row(fixture.top));
      return { ...fixture, value, view };
    }

    it('drags a row below another and shows the drop hint', async () => {
      const { background, top, value } = mounted();
      // The lower half of the bottom row means "below it" in display order,
      // which is stack index 0.
      await carry(row(top), row(background), 34);
      expect(row(background).className).toContain('drop-below');
      expect(row(top).className).toContain('dragging');
      await pointer('pointerup', row(background), { y: 34 });
      expect(value.onreorder).toHaveBeenCalledWith(top.id, null, 0);
      expect(row(background).className).not.toContain('drop-below');
      expect(row(top).className).not.toContain('dragging');
    });

    it('drags a row above another', async () => {
      const { background, top, value } = mounted();
      await carry(row(top), row(background), 4);
      expect(row(background).className).toContain('drop-above');
      await pointer('pointerup', row(background), { y: 4 });
      expect(value.onreorder).toHaveBeenCalledWith(top.id, null, 1);
    });

    // The host's native file drop swallows HTML5 drag events on Windows, so a row that
    // relied on them would look right here and do nothing in the packaged window.
    it('does not rely on HTML5 drag and drop', () => {
      const { top } = mounted();
      expect(row(top).getAttribute('draggable')).toBeNull();
    });

    it('takes a press that barely moves as a click', async () => {
      const { background, value } = mounted();
      const name = screen.getByRole('button', { name: 'Select Background' });
      await pointer('pointerdown', name, { y: 10 });
      under(row(background));
      await pointer('pointermove', name, { y: 12 });
      await pointer('pointerup', name, { y: 12 });
      await fireEvent.click(name);
      expect(value.onselect).toHaveBeenCalledWith(background.id, false);
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it('does not also click the row a drag was released on, but lets the next click through', async () => {
      const { top, value } = mounted();
      const name = screen.getByRole('button', { name: 'Select Sky' });
      await drag(name, row(top), 30);
      await fireEvent.click(name);
      expect(value.onselect).not.toHaveBeenCalled();
      await fireEvent.click(name);
      expect(value.onselect).toHaveBeenCalledWith(top.id, false);
    });

    it('ignores a drop of a row onto itself', async () => {
      const { top, value } = mounted();
      await drag(row(top), row(top), 34);
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it('cancels with Escape', async () => {
      const { background, top, value } = mounted();
      await carry(row(top), row(background), 34);
      await fireEvent.keyDown(window, { key: 'Escape' });
      expect(row(background).className).not.toContain('drop-below');
      await pointer('pointermove', row(background), { y: 4 });
      await pointer('pointerup', row(background), { y: 4 });
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it('does nothing when released outside the list', async () => {
      const { background, top, value } = mounted();
      await carry(row(top), row(background), 34);
      under(window.document.body);
      await pointer('pointerup', window, { y: 900 });
      expect(value.onreorder).not.toHaveBeenCalled();
      expect(row(top).className).not.toContain('dragging');
    });

    it('gives up a drag whose button was released unseen', async () => {
      const { background, top, value } = mounted();
      await carry(row(top), row(background), 34);
      await pointer('pointermove', row(background), { y: 30, buttons: 0 });
      await pointer('pointerup', row(background), { y: 30 });
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it('gives up a drag when the panel becomes busy', async () => {
      const { background, top, value, view } = mounted();
      await carry(row(top), row(background), 34);
      await view.rerender({ ...value, disabled: true });
      expect(row(top).className).not.toContain('dragging');
      expect(row(background).className).not.toContain('drop-below');
      await pointer('pointerup', row(background), { y: 34 });
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it.each([
      ['the right button', { button: 2 }],
      ['a finger, which scrolls the list', { pointerType: 'touch' }]
    ])('does not start a drag with %s', async (_name, how) => {
      const { background, top, value } = mounted();
      await pointer('pointerdown', row(top), { y: 200, ...how });
      under(row(background));
      await pointer('pointermove', row(background), { y: 34 });
      await pointer('pointerup', row(background), { y: 34 });
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    it('does not start a drag from a row control', async () => {
      const { background, value } = mounted();
      await drag(screen.getByRole('button', { name: 'Hide Sky' }), row(background), 34);
      expect(value.onreorder).not.toHaveBeenCalled();
    });

    describe('drops in a taller stack', () => {
      // Bottom to top: a, b, c, d. The panel lists d first.
      function stack() {
        const layers = ['a', 'b', 'c', 'd'].map((name) => pixel(name));
        const document = { ...createDocument(16, 16, layers), activeLayerId: layers[0].id };
        return { document, a: layers[0], b: layers[1], c: layers[2], d: layers[3] };
      }

      it('puts a layer dragged up onto a row directly above that row, not one place higher', async () => {
        const { document, a, c } = stack();
        const value = props(document);
        render(LayersPanel, { props: value });
        stubBounds(row(c));
        await drag(row(a), row(c), 4);
        // With `a` taken out the stack is b, c, d; "above c" is the gap after c, index 2.
        expect(value.onreorder).toHaveBeenCalledWith(a.id, null, 2);
      });

      it('leaves a drag downward as it was', async () => {
        const { document, d, b } = stack();
        const value = props(document);
        render(LayersPanel, { props: value });
        stubBounds(row(b));
        await drag(row(d), row(b), 4);
        // "Above b" is the gap after b; nothing of `d` sits below it.
        expect(value.onreorder).toHaveBeenCalledWith(d.id, null, 2);
      });

      it('counts the layers clipped to a dragged base as leaving with it', async () => {
        const [a, b, c, d] = ['a', 'b', 'c', 'd'].map((name) => pixel(name));
        const layers = [a, b, { ...c, clipped: true }, d];
        const document = { ...createDocument(16, 16, layers), activeLayerId: b.id };
        const value = props(document);
        render(LayersPanel, { props: value });
        stubBounds(row(d));
        await drag(row(b), row(d), 4);
        // b and c leave; the stack is a, d; "above d" is the gap after d, index 2.
        expect(value.onreorder).toHaveBeenCalledWith(b.id, null, 2);
      });
    });

    it('drops a layer into a group when released over its middle', async () => {
      const loose = pixel('Loose');
      const group = createGroupLayer('Group', []);
      const document = { ...createDocument(16, 16, [loose, group]), activeLayerId: loose.id };
      const value = props(document);
      render(LayersPanel, { props: value });
      stubBounds(row(group));

      await carry(row(loose), row(group), 20);
      expect(row(group).className).toContain('drop-inside');
      await pointer('pointerup', row(group), { y: 20 });
      expect(value.onreorder).toHaveBeenCalledWith(loose.id, group.id, 0);
    });

    it('does not treat the middle of a non-group row as a drop into it', async () => {
      const { background, top, value } = mounted();
      await drag(row(top), row(background), 20);
      expect(value.onreorder).toHaveBeenCalledWith(top.id, null, 0);
    });

    it('does not start a drag from a locked layer', async () => {
      const locked = { ...pixel('Locked'), locked: true };
      const other = pixel('Other');
      const document = { ...createDocument(16, 16, [locked, other]), activeLayerId: other.id };
      const value = props(document);
      render(LayersPanel, { props: value });
      stubBounds(row(other));
      await drag(row(locked), row(other), 5);
      expect(value.onreorder).not.toHaveBeenCalled();
    });
  });

  it('switches the active editing target and explains what it changes', async () => {
    const { document } = selectedDocument();
    const value = props(document);
    const { rerender } = render(LayersPanel, { props: value });
    // No tool paints pixels yet, so the Layer target must not claim one does.
    expect(screen.getByText(/Painting the pixels of/).textContent?.replace(/\s+/g, ' '))
      .toContain('Painting the pixels of Sky is not available yet.');

    await fireEvent.click(screen.getByRole('button', { name: 'Selection' }));
    expect(value.ontargetchange).toHaveBeenCalledWith('selection');

    await rerender({ ...value, editTarget: 'selection' });
    expect(screen.getByText(/Painting changes the document selection/)).toBeTruthy();
  });

  it('only offers the mask target when the selected layer has a mask', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    const { rerender } = render(LayersPanel, { props: value });
    expect((screen.getByRole('button', { name: 'Mask' }) as HTMLButtonElement).disabled).toBe(true);

    const masked = { ...top, mask: mask() };
    const withMask = { ...document, layers: [document.layers[0], masked] };
    await rerender({ ...value, document: withMask });
    expect((screen.getByRole('button', { name: 'Mask' }) as HTMLButtonElement).disabled).toBe(false);
  });

  it('warns clearly while the mask is the editing target', async () => {
    const { document, top } = selectedDocument();
    const masked = { ...top, mask: mask() };
    const withMask = { ...document, layers: [document.layers[0], masked] };
    const value = { ...props(withMask), editTarget: 'mask' as const };
    render(LayersPanel, { props: value });
    expect(screen.getByText(/Painting changes the mask on/)).toBeTruthy();
  });

  it('chooses where global adjustments are applied', async () => {
    const { document } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    const select = screen.getByLabelText('Adjustments go to') as HTMLSelectElement;
    expect(select.value).toBe('document');
    await fireEvent.change(select, { target: { value: 'adjustmentLayer' } });
    expect(value.onadjustmenttargetchange).toHaveBeenCalledWith('adjustmentLayer');
  });

  it('offers mask creation for a layer without one', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Reveal all' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_white', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Hide all' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_black', top.id);
    expect(
      (screen.getByRole('button', { name: 'From selection' }) as HTMLButtonElement).disabled
    ).toBe(true);
  });

  it('enables creating a mask from a selection once one exists', async () => {
    const { document, top } = selectedDocument();
    const value = { ...props(document), hasSelection: true };
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'From selection' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_from_selection', top.id);
  });

  it('offers mask management once a mask exists', async () => {
    const { document, top } = selectedDocument();
    const masked = { ...top, mask: mask() };
    const withMask = { ...document, layers: [document.layers[0], masked] };
    const value = props(withMask);
    render(LayersPanel, { props: value });

    await fireEvent.click(screen.getByRole('button', { name: 'Disable' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_toggle', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Invert' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_invert', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'To selection' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_load_selection', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
    expect(value.onaction).toHaveBeenCalledWith('mask_delete', top.id);
  });

  it('raises group, merge, and flatten actions', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Group' }));
    expect(value.onaction).toHaveBeenCalledWith('group', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Merge down' }));
    expect(value.onaction).toHaveBeenCalledWith('merge_down', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Flatten' }));
    expect(value.onaction).toHaveBeenCalledWith('flatten');
    expect((screen.getByRole('button', { name: 'Ungroup' }) as HTMLButtonElement).disabled).toBe(
      true
    );
  });

  it('offers a pass-through toggle only for groups', () => {
    const { document } = selectedDocument();
    render(LayersPanel, { props: props(document) });
    expect(screen.queryByLabelText('Pass through')).toBeNull();

    const group = createGroupLayer('Group', [pixel('Child')]);
    const grouped = { ...createDocument(16, 16, [group]), activeLayerId: group.id };
    render(LayersPanel, { props: props(grouped) });
    expect(screen.getByLabelText('Pass through')).toBeTruthy();
  });

  it('raises the pass-through action and explains each mode', async () => {
    const group = createGroupLayer('Group', [pixel('Child')]);
    const document = { ...createDocument(16, 16, [group]), activeLayerId: group.id };
    const value = props(document);
    const { rerender } = render(LayersPanel, { props: value });

    expect((screen.getByLabelText('Pass through') as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText(/isolated: its adjustments stay inside it/)).toBeTruthy();

    await fireEvent.change(screen.getByLabelText('Pass through'));
    expect(value.onaction).toHaveBeenCalledWith('toggle_pass_through', group.id);

    const passThrough = createGroupLayer('Group', [pixel('Child')], undefined, false);
    await rerender({
      ...value,
      document: { ...createDocument(16, 16, [passThrough]), activeLayerId: passThrough.id }
    });
    expect((screen.getByLabelText('Pass through') as HTMLInputElement).checked).toBe(true);
    expect(screen.getByText(/also affect the layers below it/)).toBeTruthy();
  });

  describe('clipping', () => {
    it('raises the clip action for a layer that has something beneath it', async () => {
      const { document, top } = selectedDocument();
      const value = props(document);
      render(LayersPanel, { props: value });
      const box = screen.getByLabelText('Clip to layer below') as HTMLInputElement;
      expect(box.checked).toBe(false);
      expect(box.disabled).toBe(false);
      await fireEvent.change(box);
      expect(value.onaction).toHaveBeenCalledWith('toggle_clipped', top.id);
    });

    it('shows a clipped layer as clipped and the box as checked', () => {
      const background = pixel('Background');
      const top = { ...pixel('Sky'), clipped: true };
      const document = { ...createDocument(16, 16, [background, top]), activeLayerId: top.id };
      render(LayersPanel, { props: props(document) });
      expect((screen.getByLabelText('Clip to layer below') as HTMLInputElement).checked).toBe(true);
      const row = screen.getByTestId(`layer-row-${top.id}`);
      expect(row.classList.contains('clipped')).toBe(true);
      expect(within(row).getByText(/Clipped/)).toBeTruthy();
    });

    it('cannot clip the bottom layer, and says why', () => {
      const background = pixel('Background');
      const document = { ...createDocument(16, 16, [background, pixel('Sky')]), activeLayerId: background.id };
      render(LayersPanel, { props: props(document) });
      expect((screen.getByLabelText('Clip to layer below') as HTMLInputElement).disabled).toBe(true);
      expect(screen.getByText(/no layer beneath this one/)).toBeTruthy();
    });

    it('does not show a dormant flag on the bottom layer as clipped', () => {
      const background = { ...pixel('Background'), clipped: true };
      const document = { ...createDocument(16, 16, [background, pixel('Sky')]), activeLayerId: background.id };
      render(LayersPanel, { props: props(document) });
      expect(screen.getByTestId(`layer-row-${background.id}`).classList.contains('clipped')).toBe(false);
      expect((screen.getByLabelText('Clip to layer below') as HTMLInputElement).checked).toBe(false);
    });
  });

  it('locks the blend mode to Normal for a pass-through group', async () => {
    const passThrough = createGroupLayer('Group', [pixel('Child')], undefined, false);
    const document = { ...createDocument(16, 16, [passThrough]), activeLayerId: passThrough.id };
    render(LayersPanel, { props: props(document) });
    expect((screen.getByLabelText('Blend') as HTMLSelectElement).disabled).toBe(true);
  });

  it('enables ungroup only for a selected group', () => {
    const group = createGroupLayer('Group', [pixel('Child')]);
    const document = { ...createDocument(16, 16, [group]), activeLayerId: group.id };
    render(LayersPanel, { props: props(document) });
    expect((screen.getByRole('button', { name: 'Ungroup' }) as HTMLButtonElement).disabled).toBe(
      false
    );
    expect((screen.getByRole('button', { name: 'Group' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('opens an adjustment layer for editing on double click', async () => {
    const adjustment = createAdjustmentLayer('Curves', { type: 'grayscale' });
    const document = { ...createDocument(16, 16, [adjustment]), activeLayerId: adjustment.id };
    const value = props(document);
    render(LayersPanel, { props: value });

    await fireEvent.dblClick(screen.getByRole('button', { name: 'Select Curves' }));
    expect(value.onaction).toHaveBeenCalledWith('edit_adjustment', adjustment.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Edit adjustment' }));
    expect(value.onaction).toHaveBeenCalledWith('edit_adjustment', adjustment.id);
  });

  it('labels adjustment layers by type and hides pixel-only actions', () => {
    const adjustment = createAdjustmentLayer('Curves', { type: 'grayscale' });
    const document = { ...createDocument(16, 16, [adjustment]), activeLayerId: adjustment.id };
    render(LayersPanel, { props: props(document) });
    expect(screen.getByText(/Adjustment layer/)).toBeTruthy();
    expect(
      (screen.getByRole('button', { name: 'Rasterize' }) as HTMLButtonElement).disabled
    ).toBe(true);
    expect((screen.getByRole('button', { name: 'Layer' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('raises transform actions for pixel layers', async () => {
    const { document, top } = selectedDocument();
    const value = props(document);
    render(LayersPanel, { props: value });
    await fireEvent.click(screen.getByRole('button', { name: 'Reset transform' }));
    expect(value.onaction).toHaveBeenCalledWith('reset_transform', top.id);
    await fireEvent.click(screen.getByRole('button', { name: 'Rasterize' }));
    expect(value.onaction).toHaveBeenCalledWith('rasterize_transform', top.id);
  });

  it('shows non-default blend mode and opacity on the row itself', () => {
    const styled = { ...pixel('Styled'), blendMode: 'multiply' as const, opacity: 0.5 };
    const document = createDocument(16, 16, [styled]);
    render(LayersPanel, { props: props(document) });
    const row = screen.getAllByRole('treeitem')[0];
    expect(within(row).getByText(/Multiply/)).toBeTruthy();
    expect(within(row).getByText(/50%/)).toBeTruthy();
  });

  it('disables every control while the panel is disabled', () => {
    const { document } = selectedDocument();
    const value = { ...props(document), disabled: true };
    const { container } = render(LayersPanel, { props: value });
    const enabled = [...container.querySelectorAll('button')].filter(
      (button) => !(button as HTMLButtonElement).disabled
    );
    expect(enabled).toHaveLength(0);
  });
});
