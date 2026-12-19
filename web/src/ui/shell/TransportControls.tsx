/**
 * Play / pause / step and speed, bound to `POST /runs/{id}/clock` and the `clock` channel (docs/12 §4). Disabled when
 * viewing a stored run.
 */
import { CLOCK_SPEEDS, type ClockSpeed } from '../../lib/types.ts';
import { Button } from '../kit.tsx';
import { useClock, useClockCommand, useReadOnly } from './queries.ts';

export function TransportControls() {
  const { clock } = useClock();
  const cmd = useClockCommand();
  const readOnly = useReadOnly();
  const paused = clock?.paused ?? true;
  const disabled = readOnly || !clock;
  return (
    <fieldset className="m-0 flex items-center gap-1 border-0 p-0">
      <legend className="sr-only">Clock controls</legend>
      <Button
        variant="ghost"
        icon={paused ? 'play' : 'pause'}
        aria-label={paused ? 'Play' : 'Pause'}
        title={paused ? 'Play (Space)' : 'Pause (Space)'}
        disabled={disabled}
        data-testid="clock-play"
        onClick={() => cmd.mutate({ action: paused ? 'play' : 'pause', speed: clock?.speed || 60 })}
      />
      <Button
        variant="ghost"
        icon="step"
        aria-label="Step one minute"
        title="Step one minute (.)"
        disabled={disabled}
        data-testid="clock-step"
        onClick={() => cmd.mutate({ action: 'step', step: 'minute' })}
      />
      <Button
        variant="ghost"
        icon="stepScan"
        aria-label="Step to the next scan"
        title="Step to the next scan (Shift .)"
        disabled={disabled}
        onClick={() => cmd.mutate({ action: 'step', step: 'scan' })}
      />
      <label className="sr-only" htmlFor="clock-speed">
        Speed
      </label>
      <select
        id="clock-speed"
        className="as-input h-control w-auto tabular"
        value={clock?.speed ?? 60}
        disabled={disabled}
        data-testid="clock-speed"
        onChange={(e) => cmd.mutate({ action: paused ? 'pause' : 'play', speed: Number(e.target.value) as ClockSpeed })}
      >
        {CLOCK_SPEEDS.map((s) => (
          <option key={s} value={s}>
            {s}×
          </option>
        ))}
      </select>
    </fieldset>
  );
}
