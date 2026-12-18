# ESP WiFi Standard — Documentation Index

## Start Here
- **[../CLAUDE.md](../CLAUDE.md)** — Project overview, architecture, setup instructions
- **[../README.md](../README.md)** — Quick start and project description

---

## Phase Documentation

### Phase 0: Baseline & Assessment ✅
- [BUILD_BASELINE.md](BUILD_BASELINE.md) — Compilation baseline and warning analysis
- [CODEBASE_MAP.md](CODEBASE_MAP.md) — Code structure and file organization

### Phase 1: Foundation ✅
- [GAMEPLAN.md](GAMEPLAN.md) — Full 4-phase roadmap (15 tasks, 50-70 hours)
- [PHASE1_PROGRESS.md](PHASE1_PROGRESS.md) — Detailed Phase 1 progress report
- [PHASE1_COMPLETE.md](PHASE1_COMPLETE.md) — Phase 1 completion summary
- [SENSOR_PLACEHOLDERS.md](SENSOR_PLACEHOLDERS.md) — Guide for integrating real sensor datasheets

### Phase 2+: Future
- [GAMEPLAN.md](GAMEPLAN.md) — See sections for Phase 2, 3, 4

---

## Analysis & Review

- [CODE_ANALYSIS.md](CODE_ANALYSIS.md) — Detailed analysis of all 20 identified issues
- [SESSION_SUMMARY.md](SESSION_SUMMARY.md) — Session-by-session progress notes

---

## Testing

- [TEST_SUITE.md](TEST_SUITE.md) — Test infrastructure setup and structure
- [TEST_VERIFICATION_RESULTS.md](TEST_VERIFICATION_RESULTS.md) — Test execution results
- [TESTING.md](TESTING.md) — Testing guidelines and approach
- [VERIFY_TESTS.md](VERIFY_TESTS.md) — Manual test verification checklist

---

## Quick Navigation

| Need | Document |
|------|----------|
| Project overview | [../CLAUDE.md](../CLAUDE.md) |
| Task roadmap | [GAMEPLAN.md](GAMEPLAN.md) |
| Current status | [PHASE1_COMPLETE.md](PHASE1_COMPLETE.md) |
| Code issues | [CODE_ANALYSIS.md](CODE_ANALYSIS.md) |
| How to test | [TESTING.md](TESTING.md) |
| Sensor integration | [SENSOR_PLACEHOLDERS.md](SENSOR_PLACEHOLDERS.md) |

---

## Convention

**All new documentation should be created in this `/docs` folder.**

When adding new docs:
1. Create file in `/docs/` (not root)
2. Add entry to this INDEX.md
3. Link from relevant root files (CLAUDE.md, README.md) if it's a main reference

**Keep root level clean**: Only README.md and CLAUDE.md stay at root level.
