import { describe, expect, it } from 'vitest';
import {
  bounded,
  type ColumnModel,
  changedCells,
  deriveView,
  filterRows,
  freezeOrder,
  moveSelection,
  PAGE,
  parseShown,
  parseSort,
  serializeSort,
  sortRows,
  toggleSort,
} from '../src/ui/table/model.ts';

interface Row {
  k: string;
  score: number | null;
  name: string;
  sector: string;
}
const cols: ColumnModel<Row>[] = [
  { id: 'k', header: 'Key', sortValue: (r) => r.k, filterText: (r) => r.k },
  { id: 'score', header: 'Score', numeric: true, sortValue: (r) => r.score, firstDir: 'desc' },
  { id: 'name', header: 'Name', sortValue: (r) => r.name, filterText: (r) => r.name },
  { id: 'sector', header: 'Sector', sortValue: (r) => r.sector, filterText: (r) => r.sector },
  { id: 'spark', header: 'Spark' },
];
const rows: Row[] = [
  { k: 'a', score: 3, name: 'Alpha', sector: 'tech' },
  { k: 'b', score: null, name: 'Beta', sector: 'energy' },
  { k: 'c', score: 3, name: 'Gamma', sector: 'tech' },
  { k: 'd', score: 10, name: 'Delta 2', sector: 'energy' },
  { k: 'e', score: 1, name: 'Delta 10', sector: 'tech' },
];
const keys = (rs: Row[]) => rs.map((r) => r.k).join('');

describe('sort keys', () => {
  it('parse and serialise round-trip, dropping unknown and unsortable columns', () => {
    const k = parseSort('score:desc,name,nope,spark,score', cols);
    expect(k).toEqual([
      { id: 'score', dir: 'desc' },
      { id: 'name', dir: 'asc' },
    ]);
    expect(serializeSort(k)).toBe('score:desc,name');
    expect(parseSort(null)).toEqual([]);
  });
  it('toggle cycles first → other → off, alone or added with Shift', () => {
    let k = toggleSort([], 'score', false, 'desc');
    expect(k).toEqual([{ id: 'score', dir: 'desc' }]);
    k = toggleSort(k, 'score', false, 'desc');
    expect(k).toEqual([{ id: 'score', dir: 'asc' }]);
    expect(toggleSort(k, 'score', false, 'desc')).toEqual([]);
    k = toggleSort([{ id: 'score', dir: 'desc' }], 'name', true);
    expect(k).toEqual([
      { id: 'score', dir: 'desc' },
      { id: 'name', dir: 'asc' },
    ]);
    expect(toggleSort(k, 'name', false)).toEqual([{ id: 'name', dir: 'desc' }]);
    k = toggleSort(toggleSort(k, 'name', true), 'name', true);
    expect(k).toEqual([{ id: 'score', dir: 'desc' }]);
  });
});

describe('sortRows', () => {
  it('is stable and puts missing last in both directions', () => {
    expect(keys(sortRows(rows, cols, [{ id: 'score', dir: 'desc' }]))).toBe('daceb');
    expect(keys(sortRows(rows, cols, [{ id: 'score', dir: 'asc' }]))).toBe('eacdb');
  });
  it('uses later keys for ties', () => {
    expect(
      keys(
        sortRows(rows, cols, [
          { id: 'score', dir: 'desc' },
          { id: 'name', dir: 'desc' },
        ]),
      ),
    ).toBe('dcaeb');
  });
  it('compares strings naturally', () => {
    expect(keys(sortRows(rows, cols, [{ id: 'name', dir: 'asc' }]))).toBe('abdec');
  });
  it('ignores unknown keys and does not mutate input', () => {
    const copy = rows.slice();
    expect(keys(sortRows(rows, cols, [{ id: 'spark', dir: 'asc' }]))).toBe('abcde');
    expect(rows).toEqual(copy);
  });
});

describe('filterRows', () => {
  it('matches every term case-insensitively across filterable columns', () => {
    expect(keys(filterRows(rows, cols, 'TECH'))).toBe('ace');
    expect(keys(filterRows(rows, cols, 'delta energy'))).toBe('d');
    expect(keys(filterRows(rows, cols, '  '))).toBe('abcde');
    expect(keys(filterRows(rows, cols, 'zzz'))).toBe('');
  });
});

describe('bounded rows', () => {
  const many = Array.from({ length: 123 }, (_, i) => i);
  it('shows a page, then more, counting the whole set', () => {
    const b = bounded(many, PAGE);
    expect(b.visible).toHaveLength(50);
    expect(b.total).toBe(123);
    expect(b.hasMore).toBe(true);
    expect(b.next).toBe(100);
    expect(b.moreCount).toBe(50);
    const c = bounded(many, 100);
    expect(c.moreCount).toBe(23);
    expect(bounded(many, 150).hasMore).toBe(false);
  });
  it('parses the count from the URL', () => {
    expect(parseShown(null)).toBe(50);
    expect(parseShown('abc')).toBe(50);
    expect(parseShown('10')).toBe(50);
    expect(parseShown('100')).toBe(100);
    expect(parseShown('120')).toBe(150);
  });
});

describe('selection', () => {
  const ks = ['a', 'b', 'c'];
  it('moves with j/k and stops at the ends', () => {
    expect(moveSelection(ks, null, 1)).toBe('a');
    expect(moveSelection(ks, null, -1)).toBe('c');
    expect(moveSelection(ks, 'a', 1)).toBe('b');
    expect(moveSelection(ks, 'c', 1)).toBe('c');
    expect(moveSelection(ks, 'a', -1)).toBe('a');
    expect(moveSelection(ks, 'zz', 1)).toBe('a');
    expect(moveSelection([], 'a', 1)).toBeNull();
  });
});

describe('frozen order', () => {
  it('keeps previous order, drops gone rows, appends new ones', () => {
    const sorted = [rows[3]!, rows[0]!, rows[2]!, rows[4]!];
    expect(keys(freezeOrder(['a', 'b', 'c', 'd'], sorted, (r) => r.k))).toBe('acde');
  });
  it('deriveView applies filter, sort, freeze and bounds', () => {
    const v = deriveView({
      rows,
      columns: cols,
      rowKey: (r) => r.k,
      sort: [{ id: 'score', dir: 'desc' }],
      filter: 'tech',
      shown: 50,
    });
    expect(v.order).toEqual(['a', 'c', 'e']);
    expect(v.all).toBe(5);
    expect(v.total).toBe(3);
    const f = deriveView({
      ...v,
      rows,
      columns: cols,
      rowKey: (r) => r.k,
      sort: [{ id: 'score', dir: 'asc' }],
      filter: 'tech',
      shown: 50,
      frozen: v.order,
    });
    expect(f.order).toEqual(['a', 'c', 'e']);
  });
});

describe('changed cells', () => {
  it('reports only cells that existed and changed', () => {
    const prev = new Map([
      ['a|last', '1.00'],
      ['a|chg', '+1.0%'],
    ]);
    const next = new Map([
      ['a|last', '1.01'],
      ['a|chg', '+1.0%'],
      ['b|last', '2.00'],
    ]);
    expect([...changedCells(prev, next)]).toEqual(['a|last']);
  });
});
