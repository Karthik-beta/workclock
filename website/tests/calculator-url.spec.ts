// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';
import { type CalculatorState, decodeState, defaultState, encodeState } from '../lib/calculator';

test('calculator state survives the URL fragment', () => {
  const between: CalculatorState = { ...defaultState, mode: 'between', breakTime: null, holidays: [] };
  for (const state of [defaultState, between]) {
    expect(decodeState(`#${encodeState(state)}`)).toEqual(state);
  }
});

test('a malformed calculator fragment is rejected', () => {
  const good = encodeState(defaultState);
  const bad = [
    '',
    '#main-content',
    'v=1',
    good.replace('v=1', 'v=2'),
    good.replace('hours=8', 'hours=-1'),
    good.replace('hours=8', 'hours=1e9'),
    good.replace('hours=8', 'hours=0.001'),
    good.replace('2026-12-24T', '2026-02-30T'),
    good.replace('2026-12-24T', '0002-12-24T'),
    good.replace('09%3A00', '25%3A00'),
    good.replace('mon', 'funday'),
    good.replace('Europe%2FLondon', 'Mars%2FBase'),
    good.replace('2026-12-25', 'tomorrow'),
    `${good}&x=${'a'.repeat(5000)}`,
  ];
  for (const hash of bad) expect(decodeState(hash), hash).toBeNull();
});
