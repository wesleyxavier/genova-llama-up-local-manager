import { Injectable, OnDestroy, signal } from '@angular/core';

@Injectable({ providedIn: 'root' })
export class UptimeClockService implements OnDestroy {
  readonly nowMs = signal<number>(Date.now());
  private readonly timerId: ReturnType<typeof setInterval>;

  constructor() {
    this.timerId = setInterval(() => {
      this.nowMs.set(Date.now());
    }, 250);
  }

  ngOnDestroy(): void {
    clearInterval(this.timerId);
  }

  formatUptime(activatedAtEpochMs: number | null, referenceNowMs = this.nowMs()): string {
    if (activatedAtEpochMs === null || activatedAtEpochMs <= 0) {
      return '00:00:00';
    }
    const elapsedSecs = Math.max(0, Math.floor((referenceNowMs - activatedAtEpochMs) / 1000));
    const hours = Math.floor(elapsedSecs / 3600);
    const minutes = Math.floor((elapsedSecs % 3600) / 60);
    const seconds = elapsedSecs % 60;
    return [hours, minutes, seconds].map((n) => String(n).padStart(2, '0')).join(':');
  }
}
