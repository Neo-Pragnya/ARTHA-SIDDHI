/** The rail (docs/12 §4): one item per screen, icon and short label; the active item has a marker, not only colour. */
import { NavLink, useLocation } from 'react-router';
import { Icon } from '../icons.tsx';
import { SCREENS, screenOf, withRun } from './screens.ts';

export function Rail() {
  const loc = useLocation();
  const active = screenOf(loc.pathname)?.id;
  return (
    <nav aria-label="Screens" className="w-[var(--as-rail-w)] flex-none border-r border-border bg-surface">
      <ul className="m-0 flex list-none flex-col gap-0.5 p-1">
        {SCREENS.map((s) => {
          const on = s.id === active;
          return (
            <li key={s.id}>
              <NavLink
                to={withRun(s.path, loc.search)}
                aria-current={on ? 'page' : undefined}
                title={`${s.label} (g ${s.key})`}
                className={`relative flex flex-col items-center gap-0.5 rounded-2 px-1 py-2 text-meta no-underline ${
                  on ? 'bg-accent-bg font-semibold text-text' : 'text-muted hover:bg-surface-2 hover:text-text'
                }`}
              >
                {on && <span aria-hidden="true" className="absolute inset-y-2 left-0 w-0.5 rounded-full bg-accent" />}
                <Icon name={s.icon} className="h-5 w-5" />
                <span>{s.short}</span>
              </NavLink>
            </li>
          );
        })}
      </ul>
    </nav>
  );
}
