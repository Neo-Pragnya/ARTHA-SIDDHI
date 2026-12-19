/** A screen not built yet: its title and which package builds it (replaced by that package's page). */
import { Empty, PageHeader } from './kit.tsx';

export function Placeholder({
  title,
  subtitle,
  pkg,
  spec,
}: {
  title: string;
  subtitle: string;
  pkg: string;
  spec: string;
}) {
  return (
    <div>
      <PageHeader title={title} subtitle={subtitle} />
      <div className="px-4 pb-4">
        <Empty title={`${title} is built by ${pkg}.`}>
          This placeholder keeps the route, shortcut and command-menu entry stable. Specification: {spec}.
        </Empty>
      </div>
    </div>
  );
}
