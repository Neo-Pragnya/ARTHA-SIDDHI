/** Symbol — placeholder until WP-20 builds it (docs/12 §6.2). The ticker comes from the route `/symbol/:ticker`. */
import { useParams } from 'react-router';
import { Placeholder } from '../../ui/Placeholder.tsx';

export default function SymbolPage() {
  const { ticker = '' } = useParams();
  return (
    <Placeholder
      title={`Symbol ${ticker.toUpperCase()}`}
      subtitle="One symbol in depth: chart, features, plans, trades, catalysts, truth."
      pkg="WP-20"
      spec="docs/12 §6.2"
    />
  );
}
