# M0 kill-switch replay — first halt-list

- outcome: **progressed**
- continuation POSTs: 0
- navigations: 0
- timers left queued: 1
- DOM challenge markers: ['challenge-platform', 'challenges.cloudflare.com']
- script errors: 0, console errors: 0
- ledger entries: 3
- mock sanity: OK
- divergences: 1

## Halt list (owner-classified)

1. `mock_artifact` — mock_404: mock does not serve this path (real origin may) (http://127.0.0.1:8787/favicon.ico)
2. `engine_gap_implementable` — structural: performance.memory is undefined; real Chrome 124 exposes it (deprecated but present). Honest fix requires host-measured heap, never fabricated.
3. `stale_issuance_artifact` — structural: the archive holds shell + orchestrate only; the challenge widget frame content and live continuation state are issuance-time. Even a perfect engine replay parks at this boundary — live clearance is M2

## Divergence telemetry

- mock_404: http://127.0.0.1:8787/favicon.ico — mock does not serve this path (real origin may)

---

Outcomes are engine-capability classifications. A mock pass or
halt says nothing about live clearance (the archived tokens are
time-stale by design; live issuance is M2+).