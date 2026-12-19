/** Unknown address inside the console. */
import { Link } from 'react-router';
import { Empty, PageHeader } from '../../ui/kit.tsx';

export default function NotFoundPage() {
  return (
    <div>
      <PageHeader title="Not found" />
      <div className="px-4">
        <Empty title="There is no screen at this address." action={<Link to="/">Go to the Desk</Link>} />
      </div>
    </div>
  );
}
