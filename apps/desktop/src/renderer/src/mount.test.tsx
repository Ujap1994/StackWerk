// @vitest-environment jsdom
import { act, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { fakeApi } from '../../../test/fake-renderer';
import { mount } from './mount';

describe('mount', () => {
  it('renders the app into the element', async () => {
    const element = document.createElement('div');
    document.body.append(element);
    const root = mount(element, fakeApi().api, window);
    expect(await screen.findByTestId('welcome')).toBeInTheDocument();
    act(() => {
      root.unmount();
    });
  });

  it('needs a root element', () => {
    expect(() => mount(null, fakeApi().api, window)).toThrow('the page has no #root element');
  });
});
