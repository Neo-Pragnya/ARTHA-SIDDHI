/** Appearance (theme, density) and the shortcut list — the same list the key handler reads (`shortcuts.ts`). */
import { type Density, setDensity, setThemeChoice, type ThemeChoice, useTheme } from '../../lib/theme.ts';
import { Keys } from '../../ui/kit.tsx';
import { isMacPlatform, SHORTCUTS } from '../../ui/shell/shortcuts.ts';

function Choice<T extends string>({
  legend,
  name,
  value,
  options,
  onChange,
}: {
  legend: string;
  name: string;
  value: T;
  options: readonly { id: T; label: string; hint: string }[];
  onChange: (v: T) => void;
}) {
  return (
    <fieldset className="m-0 flex min-w-0 flex-col gap-1 rounded-2 border border-border p-3">
      <legend className="px-1 text-meta font-semibold text-muted">{legend}</legend>
      {options.map((o) => (
        <label key={o.id} className="flex cursor-pointer items-center gap-2 text-row">
          <input type="radio" name={name} value={o.id} checked={value === o.id} onChange={() => onChange(o.id)} />
          <span>{o.label}</span>
          <span className="text-meta text-muted">{o.hint}</span>
        </label>
      ))}
    </fieldset>
  );
}

export function AppearancePanel() {
  const { choice, theme, density } = useTheme();
  return (
    <div className="grid max-w-3xl gap-3 sm:grid-cols-2">
      <Choice<ThemeChoice>
        legend={`Theme · now ${theme}`}
        name="theme"
        value={choice}
        onChange={setThemeChoice}
        options={[
          { id: 'dark', label: 'Dark', hint: 'default' },
          { id: 'light', label: 'Light', hint: '' },
          { id: 'system', label: 'Follow the device', hint: '' },
        ]}
      />
      <Choice<Density>
        legend="Density"
        name="density"
        value={density}
        onChange={setDensity}
        options={[
          { id: 'compact', label: 'Compact', hint: '28 px rows, default' },
          { id: 'comfortable', label: 'Comfortable', hint: '36 px rows' },
        ]}
      />
    </div>
  );
}

export function ShortcutList() {
  const mac = typeof navigator !== 'undefined' && isMacPlatform(navigator.platform);
  const groups = [...new Set(SHORTCUTS.map((s) => s.group))];
  return (
    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      {groups.map((g) => (
        <section key={g} aria-label={g} className="min-w-0">
          <h3 className="m-0 mb-1 text-meta font-semibold text-muted">{g}</h3>
          <dl className="m-0 flex flex-col gap-1">
            {SHORTCUTS.filter((s) => s.group === g).map((s) => (
              <div key={s.what} className="flex items-center justify-between gap-2">
                <dt className="text-row">{s.what}</dt>
                <dd className="m-0 flex-none">
                  <Keys keys={s.keys(mac)} />
                </dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </div>
  );
}
