/** The `?` help sheet: the same list the key handler reads (`shortcuts.ts`). */
import { Dialog, Keys } from '../kit.tsx';
import { useUi } from '../store.ts';
import { isMacPlatform, SHORTCUTS } from './shortcuts.ts';

export function ShortcutHelp() {
  const open = useUi((s) => s.helpOpen);
  const setOpen = useUi((s) => s.setHelpOpen);
  const mac = typeof navigator !== 'undefined' && isMacPlatform(navigator.platform);
  const groups = [...new Set(SHORTCUTS.map((s) => s.group))];
  return (
    <Dialog open={open} onClose={() => setOpen(false)} title="Keyboard shortcuts" className="w-[min(92vw,40rem)]">
      <div className="grid gap-4 sm:grid-cols-2">
        {groups.map((g) => (
          <section key={g} aria-label={g}>
            <h3 className="m-0 mb-1 text-meta font-semibold text-muted">{g}</h3>
            <dl className="m-0 flex flex-col gap-1">
              {SHORTCUTS.filter((s) => s.group === g).map((s) => (
                <div key={s.what} className="flex items-center justify-between gap-2">
                  <dt className="text-row">{s.what}</dt>
                  <dd className="m-0">
                    <Keys keys={s.keys(mac)} />
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
      <p className="m-0 mt-3 text-meta text-muted">Shortcuts do nothing while you type in a field.</p>
    </Dialog>
  );
}
