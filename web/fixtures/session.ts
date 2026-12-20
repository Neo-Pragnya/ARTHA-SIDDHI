/**
 * The scripted fixture session: market + paper account + virtual clock. It honours play / pause / step / speed,
 * takes a scan every 5 virtual minutes in the regular session, and reports what changed so the fixture server can
 * push WebSocket frames. Browser-safe (no Node imports), so the kit gallery can run it in the page too.
 */
import { toTs } from '../src/lib/time.ts';
import type {
  AlertData,
  BucketId,
  CatalystItem,
  ClockCommand,
  ClockSpeed,
  ClockState,
  CommandAck,
  Halt,
  ManualOrderAck,
  ManualOrderBody,
  RunInfo,
  ScreenerSnapshot,
  Session,
} from '../src/lib/types.ts';
import { bucketAtMinute, runConfig, runInfo } from './builders.ts';
import { Market } from './market.ts';
import { Account, type Changes } from './trading.ts';

export const FIXTURE_RUN_ID = 'run_7k2m4q8x1c9d';
export const FIXTURE_DAY = '2025-01-14';
export const SESSIONS = 5;

export interface StepReport {
  minutes: number;
  /** Symbol ids whose 1-minute bar completed (all, in fixtures). */
  bars: boolean;
  scan: boolean;
  changes: Changes;
  alerts: AlertData[];
}

export class FixtureSession {
  readonly market: Market;
  readonly account: Account;
  paused = true;
  speed: ClockSpeed = 60;
  sessionsDone = 0;
  stopped = false;
  lastScan: ScreenerSnapshot | null = null;
  scanTimes: string[] = [];
  catalysts: CatalystItem[];
  halts: Halt[];
  private alerts: AlertData[] = [];
  private scanned = false;

  constructor(
    readonly seed = 7,
    warmTo: [number, number] = [10, 20],
  ) {
    this.market = new Market(seed, FIXTURE_DAY);
    this.account = new Account(this.market, FIXTURE_RUN_ID);
    const ids = this.market.syms.map((s) => s.spec.info.id);
    this.catalysts = ids
      .filter((id) => id % 13 === 3)
      .map((id, i) => ({
        id: i + 1,
        symbol: id,
        ts: toTs(this.market.now - 45 * 60_000),
        kind: i % 2 ? 'contract' : 'earnings',
        headline: `Synthetic headline for ${this.market.syms[id]!.spec.info.ticker}: ${i % 2 ? 'contract award' : 'quarterly results'}`,
        credibility: 0.8,
        sentiment: 0.4,
      }));
    const micro = this.market.syms.find((s) => s.spec.info.archetype === 'micro_cap');
    this.halts = micro
      ? [
          {
            symbol: micro.spec.info.id,
            start: toTs(this.market.now + 100 * 60_000),
            end: toTs(this.market.now + 105 * 60_000),
            code: 'volatility',
          },
        ]
      : [];
    const target = (warmTo[0] - 8) * 60 + warmTo[1];
    this.run(target);
    this.drain();
  }

  get runId(): string {
    return FIXTURE_RUN_ID;
  }

  bucket(): BucketId | null {
    return bucketAtMinute(this.market.wallMinute());
  }

  session(): Session {
    const m = this.market.minuteOfSession;
    if (m < -150) return 'closed';
    if (m < 0) return 'pre';
    if (m < 390) return 'regular';
    return m < 630 ? 'post' : 'closed';
  }

  clock(): ClockState {
    const m = this.market.minuteOfSession;
    return {
      now: toTs(this.market.now),
      speed: this.speed,
      paused: this.paused,
      day: this.market.day,
      session: this.session(),
      bucket: this.bucket(),
      minute_of_session: m >= 0 && m <= 390 ? m : null,
      sessions_done: this.sessionsDone,
      sessions: SESSIONS,
      status: this.runInfo().status,
    };
  }

  /** Set by `POST /cases/{id}/run` with `paused` (fixtures/cases.ts): the active run is that case's run. */
  caseRun: { id: string; symbol: number | null } | null = null;

  runInfo(): RunInfo {
    const config = runConfig(
      FIXTURE_RUN_ID,
      this.seed,
      FIXTURE_DAY,
      SESSIONS,
      this.caseRun ? `exercise: case: ${this.caseRun.id}` : 'Fixture paper session',
    );
    if (this.caseRun?.symbol != null)
      config.market = {
        ...config.market,
        scripts: [
          {
            type: 'path',
            symbol: this.caseRun.symbol,
            day_offset: 0,
            waypoints: [
              [0, 50],
              [390, 50],
            ],
            noise: 0,
          } as never,
        ],
      };
    return runInfo(
      config,
      this.stopped ? 'completed' : this.paused ? 'paused' : 'running',
      toTs(this.market.now),
      this.sessionsDone,
      this.account.ledger.length + this.account.orders.length + this.account.plans.length,
    );
  }

  /** One virtual minute: market bar, account processing, a scan on 5-minute boundaries. */
  stepMinute(): void {
    const prevBucket = this.bucket();
    this.market.step();
    const m = this.market.minuteOfSession;
    if (m >= 15 && m < 390 && m % 5 === 0) {
      this.lastScan = this.market.screener(this.holding());
      this.scanTimes.push(toTs(this.market.now));
      this.account.onScan(this.lastScan, this.bucket());
      this.scanned = true;
    }
    this.account.onMinute();
    if (m === 390 + 30) {
      this.market.nextDay();
      this.account.onNewDay();
      this.sessionsDone = Math.min(SESSIONS, this.sessionsDone + 1);
      this.alerts.push({
        kind: 'run_status',
        message: `Session ${this.sessionsDone} of ${SESSIONS} complete`,
        at: toTs(this.market.now),
        kill: null,
        status: this.runInfo().status,
      });
    }
    if (prevBucket !== this.bucket() && this.lastScan === null) this.lastScan = this.market.screener(this.holding());
  }

  holding() {
    return {
      plans: new Set(
        this.account.plans
          .filter((p) => !['closed', 'expired', 'rejected', 'cancelled'].includes(p.status))
          .map((p) => p.symbol),
      ),
      positions: new Set([...this.account.positions.keys()]),
    };
  }

  private pendingMinutes = 0;

  /** Runs `n` minutes without reporting (the server drains the report on its next tick). */
  run(n: number): void {
    for (let i = 0; i < n; i++) this.stepMinute();
    this.pendingMinutes += n;
  }

  /** What changed since the last drain. */
  drain(): StepReport {
    const report: StepReport = {
      minutes: this.pendingMinutes,
      bars: this.pendingMinutes > 0,
      scan: this.scanned,
      changes: this.account.drainChanges(),
      alerts: this.alerts,
    };
    this.pendingMinutes = 0;
    this.scanned = false;
    this.alerts = [];
    return report;
  }

  /** Runs `n` minutes and reports what changed. */
  advance(n: number): StepReport {
    this.run(n);
    return this.drain();
  }

  /** Minutes until the next step target of a clock `step` command. */
  minutesFor(step: ClockCommand['step']): number {
    const m = this.market.minuteOfSession;
    switch (step) {
      case 'scan':
        return 5 - (((m % 5) + 5) % 5) || 5;
      case 'bucket': {
        const b = this.bucket();
        let k = 1;
        while (k < 600 && bucketAtMinute(this.market.wallMinute() + k) === b) k++;
        return k;
      }
      case 'session':
        return m < 390 ? 390 - m : 390 + 30 - m + 90;
      default:
        return 1;
    }
  }

  command(cmd: ClockCommand): CommandAck {
    if (cmd.speed !== undefined && cmd.speed !== null) this.speed = cmd.speed as ClockSpeed;
    if (cmd.action === 'play') this.paused = false;
    else if (cmd.action === 'pause') this.paused = true;
    else if (cmd.action === 'stop') {
      this.paused = true;
      this.stopped = true;
    } else if (cmd.action === 'step') {
      this.paused = true;
      this.run(this.minutesFor(cmd.step ?? 'minute'));
    }
    return { accepted: true, applies_after: toTs(this.market.now) };
  }

  setKill(engage: boolean, reason: string): void {
    this.account.setKill(engage, reason);
    this.alerts.push({
      kind: 'kill_switch',
      message: engage ? `Kill switch engaged: ${reason}` : 'Kill switch armed',
      at: toTs(this.market.now),
      kill: this.account.kill,
      status: null,
    });
  }

  private manualSeq = 0;

  /**
   * A manual order through a (fixture) gate: approved when it has a stop, rejected otherwise. Like the engine, the
   * acknowledgement carries a server-made `client_ref` (`mo-N`) and the decision that follows carries the same one.
   */
  manualOrder(body: ManualOrderBody): ManualOrderAck {
    const s = this.market.byTicker(body.ticker);
    const acc = this.account;
    const clientRef = `mo-${++this.manualSeq}`;
    if (s) {
      acc.decisions.push({
        id: acc.decisions.length + 1000,
        subject: { type: 'manual', symbol: s.spec.info.id },
        as_of: toTs(this.market.now),
        approved: body.stop_px !== undefined && body.stop_px !== null,
        checks: [{ code: 'invalid_stop', passed: !!body.stop_px, value: body.stop_px ?? 0, limit: 0, binding: null }],
        policy_version: 1,
        client_ref: clientRef,
      });
      acc.changes.decisions.add(acc.decisions.length + 999);
    }
    return { accepted: true, applies_after: toTs(this.market.now), client_ref: clientRef };
  }
}
