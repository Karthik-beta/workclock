// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

'use client';
import { Check, CircleX, Link2 } from 'lucide-react';
import { useEffect, useId, useMemo, useState } from 'react';
import { CommitInput, TimeInput, field, useInvalidFields } from '@/components/week-strip/fields';
import { ScheduleFields, timeZones } from '@/components/week-strip/schedule-fields';
import { useWorkclock } from '@/components/week-strip/use-workclock';
import {
  type CalculatorState,
  calculate,
  decodeState,
  defaultState,
  encodeState,
  isStateFragment,
  maxHours,
} from '@/lib/calculator';

const label = 'text-ui font-medium text-text-2';
const datePattern = /^\d{4}-\d{2}-\d{2}$/;
const modes = [
  { mode: 'due', text: 'When is it due?' },
  { mode: 'between', text: 'Working time between two times' },
] as const;

function DateTime({
  id,
  legend,
  date,
  time,
  onDate,
  onTime,
  errorId,
  onInvalidChange,
}: {
  id: string;
  legend: string;
  date: string;
  time: string;
  onDate: (date: string) => void;
  onTime: (time: string) => void;
  errorId: string;
  onInvalidChange: (key: string, invalid: boolean) => void;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className={label}>
        {legend}
      </label>
      <div className="flex gap-1.5">
        <input
          id={id}
          type="date"
          required
          aria-describedby={errorId}
          className={`${field} min-w-0 flex-1`}
          value={date}
          onChange={(e) => {
            if (datePattern.test(e.target.value)) onDate(e.target.value);
          }}
        />
        <TimeInput
          aria-label={`${legend} time`}
          value={time}
          onCommit={onTime}
          errorId={errorId}
          onInvalidChange={onInvalidChange}
        />
      </div>
    </div>
  );
}

/** A due-date and working-time calculator whose inputs live in the URL fragment. */
export function Calculator() {
  const { workclock, error: loadError } = useWorkclock();
  const [state, setState] = useState<CalculatorState>(defaultState);
  const [badLink, setBadLink] = useState(false);
  const [edited, setEdited] = useState(false);
  const [copied, setCopied] = useState<'idle' | 'copied' | 'failed'>('idle');
  const [zones, setZones] = useState(timeZones);
  const [timeError, onInvalidChange] = useInvalidFields();
  const errorId = useId();

  useEffect(() => {
    // Set after mount: the server's zone list may differ from the browser's.
    setZones([...new Set([...timeZones, ...Intl.supportedValuesOf('timeZone')])]);
    const load = () => {
      if (!isStateFragment(location.hash)) return;
      const decoded = decodeState(location.hash);
      setBadLink(!decoded);
      setEdited(false);
      setState(decoded ?? defaultState);
    };
    load();
    window.addEventListener('hashchange', load);
    return () => window.removeEventListener('hashchange', load);
  }, []);

  const result = useMemo(
    () => (workclock ? calculate(workclock.Schedule, state) : null),
    [workclock, state],
  );
  const error = timeError
    ? 'Write times as HH:MM on a 24-hour clock, such as 09:30.'
    : result && !result.ok
      ? result.message
      : null;

  useEffect(() => {
    if (edited && result?.ok) history.replaceState(null, '', `#${encodeState(state)}`);
  }, [edited, result, state]);

  const set = (patch: Partial<CalculatorState>) => {
    setState((prev) => ({ ...prev, ...patch }));
    setEdited(true);
    setBadLink(false);
    setCopied('idle');
  };

  const copy = async () => {
    history.replaceState(null, '', `#${encodeState(state)}`);
    try {
      await navigator.clipboard.writeText(location.href);
      setCopied('copied');
    } catch {
      setCopied('failed');
    }
  };

  const ready = workclock !== null;
  const timeProps = { errorId, onInvalidChange };
  const zoneList = zones.includes(state.timeZone) ? zones : [state.timeZone, ...zones];

  return (
    <div className="grid gap-8 lg:grid-cols-[18rem_minmax(0,1fr)]">
      <fieldset
        disabled={!ready}
        className="flex min-w-0 flex-col gap-6 rounded-xl border border-rule bg-surface p-4 sm:p-6"
      >
        <legend className="sr-only">Inputs</legend>

        <div role="radiogroup" aria-label="Calculate" className="flex flex-col gap-2">
          {modes.map(({ mode, text }) => (
            <label key={mode} className="flex items-center gap-2 text-ui font-medium text-text">
              <input
                type="radio"
                name="calc-mode"
                className="size-4 accent-[var(--wc-text)]"
                checked={state.mode === mode}
                onChange={() => set({ mode })}
              />
              {text}
            </label>
          ))}
        </div>

        <DateTime
          id="calc-start"
          legend="Start"
          date={state.startDate}
          time={state.startTime}
          onDate={(startDate) => set({ startDate })}
          onTime={(startTime) => set({ startTime })}
          {...timeProps}
        />

        {state.mode === 'due' ? (
          <div className="flex flex-col gap-1.5">
            <label htmlFor="calc-hours" className={label}>
              Time to add (working hours)
            </label>
            <CommitInput
              id="calc-hours"
              type="number"
              min={0}
              max={maxHours}
              step="any"
              aria-describedby={errorId}
              className={`${field} w-28`}
              value={String(state.hours)}
              onCommit={(v) => set({ hours: Number(v) })}
            />
          </div>
        ) : (
          <DateTime
            id="calc-end"
            legend="End"
            date={state.endDate}
            time={state.endTime}
            onDate={(endDate) => set({ endDate })}
            onTime={(endTime) => set({ endTime })}
            {...timeProps}
          />
        )}

        <ScheduleFields
          idPrefix="calc"
          value={state}
          onChange={set}
          disabled={!ready}
          timeZones={zoneList}
          {...timeProps}
        />
      </fieldset>

      <section
        aria-label="Result"
        className="flex min-w-0 flex-col items-start gap-4 max-lg:order-first"
      >
        {badLink && (
          <p role="alert" className="text-ui font-medium text-danger">
            This link is not valid, so the example inputs are shown instead.
          </p>
        )}
        <div aria-live="polite" id={errorId} className="tabular-nums">
          {error ? (
            <p className="flex items-center gap-2 text-ui font-medium text-danger">
              <CircleX className="size-4 shrink-0" />
              {error}
            </p>
          ) : result?.ok ? (
            <>
              <p className="text-h2 text-text">{result.headline}</p>
              <p className="mt-2 text-body text-text-2">{result.detail}</p>
            </>
          ) : (
            <p className="text-ui text-text-2">
              {loadError ? 'The calculator could not load workclock.' : 'Loading workclock…'}
            </p>
          )}
        </div>
        <button
          type="button"
          className={`${field} inline-flex items-center gap-2 font-medium hover:border-text`}
          disabled={!ready || error !== null}
          onClick={copy}
        >
          {copied === 'copied' ? <Check className="size-4" /> : <Link2 className="size-4" />}
          Copy link
        </button>
        <p aria-live="polite" className="text-ui text-text-2">
          {copied === 'copied'
            ? 'Link copied.'
            : copied === 'failed'
              ? 'Could not copy. Copy the address from the address bar.'
              : ''}
        </p>
      </section>
    </div>
  );
}
