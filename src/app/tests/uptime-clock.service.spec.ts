import { TestBed } from '@angular/core/testing';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { UptimeClockService } from '../services/uptime-clock.service';

describe('UptimeClockService', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-11-18T12:00:00Z'));
    TestBed.configureTestingModule({});
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('returns 00:00:00 when not activated', () => {
    const svc = TestBed.inject(UptimeClockService);
    expect(svc.formatUptime(null)).toBe('00:00:00');
    expect(svc.formatUptime(0)).toBe('00:00:00');
  });

  it('computes HH:MM:SS from activatedAtEpochMs without drift after 1 hour', () => {
    const svc = TestBed.inject(UptimeClockService);
    const startEpoch = Date.now();

    expect(svc.formatUptime(startEpoch, startEpoch)).toBe('00:00:00');

    // Advance 1 hour, 2 minutes, 9 seconds
    vi.advanceTimersByTime(3729 * 1000);
    expect(svc.formatUptime(startEpoch)).toBe('01:02:09');
  });
});
