/**
 * The market preset choice of the run and backtest forms (docs/05 §12, WP-44): the server's default market,
 * `standard`, `hard` or `null`. Choosing `null` shows the null-market notice with its NULL mark at once, so nobody
 * reads a null-market result as a strategy result.
 */
import { NULL_MARKET_NOTICE } from '../../lib/notice.ts';
import { Badge, Field } from '../../ui/kit.tsx';
import { MARKET_PRESET_HELP, type MarketPresetChoice } from './model.ts';

export function MarketPresetField({
  value,
  onChange,
  testId,
}: {
  value: MarketPresetChoice;
  onChange: (v: MarketPresetChoice) => void;
  testId: string;
}) {
  return (
    <Field label="Market" hint={value ? MARKET_PRESET_HELP[value] : 'The server default market'}>
      <select
        value={value}
        onChange={(e) => onChange(e.target.value as MarketPresetChoice)}
        data-testid={testId}
        className="w-52"
      >
        <option value="">Default</option>
        <option value="standard">Standard</option>
        <option value="hard">Hard</option>
        <option value="null">Null (no edge exists)</option>
      </select>
    </Field>
  );
}

/** The NULL mark and notice shown under a form whose market preset is `null`. */
export function NullMarketNote({ value }: { value: MarketPresetChoice }) {
  if (value !== 'null') return null;
  return (
    <p className="m-0 flex flex-wrap items-center gap-2 text-meta" role="note" data-testid="null-market-form-note">
      <Badge tone="warn">
        <span aria-hidden="true">∅</span> NULL
      </Badge>
      {NULL_MARKET_NOTICE}
    </p>
  );
}
