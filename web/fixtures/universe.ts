/**
 * The fixture universe: 39 synthetic symbols plus the benchmark `ZMKT` (docs/05 §6 in miniature). Tickers are `Z`
 * plus three letters from the symbol index; names are `Synthetic <Sector> <n>`.
 */
import type { Archetype, Sector, SymbolInfo } from '../src/lib/types.ts';
import { Rng } from './rng.ts';

export const SECTORS: readonly Sector[] = [
  'communication_services',
  'consumer_discretionary',
  'consumer_staples',
  'energy',
  'financials',
  'health_care',
  'industrials',
  'information_technology',
  'materials',
  'real_estate',
  'utilities',
];

export interface ArchetypeSpec {
  archetype: Archetype;
  count: number;
  price: [number, number];
  float: [number, number];
  adv: [number, number];
  vol: [number, number];
  spread_bps: number;
}

export const ARCHETYPES: readonly ArchetypeSpec[] = [
  {
    archetype: 'large_cap',
    count: 12,
    price: [50, 500],
    float: [1e9, 5e9],
    adv: [8e6, 3e7],
    vol: [0.14, 0.26],
    spread_bps: 1.5,
  },
  {
    archetype: 'mid_cap',
    count: 14,
    price: [20, 120],
    float: [1e8, 5e8],
    adv: [2e6, 1e7],
    vol: [0.22, 0.4],
    spread_bps: 3,
  },
  {
    archetype: 'small_cap',
    count: 8,
    price: [8, 40],
    float: [2e7, 1e8],
    adv: [5e5, 3e6],
    vol: [0.35, 0.65],
    spread_bps: 8,
  },
  {
    archetype: 'micro_cap',
    count: 3,
    price: [2, 10],
    float: [8e6, 4e7],
    adv: [2e5, 2e6],
    vol: [0.55, 0.95],
    spread_bps: 30,
  },
  {
    archetype: 'nano_cap',
    count: 2,
    price: [0.5, 3],
    float: [2e6, 1e7],
    adv: [1e5, 1e6],
    vol: [0.9, 1.5],
    spread_bps: 120,
  },
];

/** `Z` plus three letters derived from the index (A–Z base 26), skipping `ZMKT`. */
export function tickerFor(i: number): string {
  const a = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const n = i + 26 * 26; // start at ZBAA so tickers look varied
  const t = `Z${a[Math.floor(n / 676) % 26]}${a[Math.floor(n / 26) % 26]}${a[n % 26]}`;
  return t === 'ZMKT' ? 'ZMKU' : t;
}

const logUniform = (r: Rng, lo: number, hi: number) => Math.exp(r.range(Math.log(lo), Math.log(hi)));
const label = (s: Sector) => s.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());

export interface SymbolSpec {
  info: SymbolInfo;
  price0: number;
  adv: number;
  vol: number;
  spread_bps: number;
  beta: number;
}

export function buildUniverse(seed: number): SymbolSpec[] {
  const r = new Rng(seed).fork(1);
  const out: SymbolSpec[] = [
    {
      info: {
        id: 0,
        ticker: 'ZMKT',
        name: 'Synthetic Market Index',
        sector: 'financials',
        archetype: 'index_etf',
        float_shares: 9e8,
        shares_out: 9e8,
        tick: 0.01,
        is_benchmark: true,
      },
      price0: 400,
      adv: 6e7,
      vol: 0.16,
      spread_bps: 0.5,
      beta: 1,
    },
  ];
  let id = 1;
  for (const a of ARCHETYPES) {
    for (let k = 0; k < a.count; k++) {
      const sector = SECTORS[(id * 7) % SECTORS.length]!;
      const float = logUniform(r, a.float[0], a.float[1]);
      const price0 = logUniform(r, a.price[0], a.price[1]);
      out.push({
        info: {
          id,
          ticker: tickerFor(id),
          name: `Synthetic ${label(sector)} ${id}`,
          sector,
          archetype: a.archetype,
          float_shares: Math.round(float),
          shares_out: Math.round(float * r.range(1.05, 1.4)),
          tick: price0 >= 1 ? 0.01 : 0.0001,
          is_benchmark: false,
        },
        price0,
        adv: logUniform(r, a.adv[0], a.adv[1]),
        vol: r.range(a.vol[0], a.vol[1]),
        spread_bps: a.spread_bps * r.range(0.7, 1.4),
        beta: Math.min(2, Math.max(0.3, 1 + 0.3 * r.normal())),
      });
      id++;
    }
  }
  return out;
}
