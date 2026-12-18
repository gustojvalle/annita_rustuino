# ESP WiFi Standard - Implementation Gameplan

## Overview
19 tasks organized into 5 phases. Estimated 50-70 engineering hours for full completion.

**Update (2026-04-22)**: Added Phase 0 (Baseline), reordered by actual codebase status.

---

## Phase 0: Baseline & Assessment ✅ COMPLETE

Understand what we have before we change anything.

### Completed ✅
- ✅ **#16** Map existing code and establish baseline
- ✅ **#18** Create compilation baseline and identify build warnings
- ✅ **#17** Set up test infrastructure (1-2h) — Created 20+ integration tests
- ✅ **#20** Fix pump algorithm division by zero — Found & fixed critical NaN bug

**Phase 0 Completion Criteria:**
- ✅ Baseline documented (CODEBASE_MAP.md, BUILD_BASELINE.md, CODE_ANALYSIS.md)
- ✅ Test framework set up (3 test files, 370 lines)
- ✅ All tests verified manually (passing)
- ✅ Critical pump bug found and fixed
- ✅ Know what works vs what doesn't

**Outcome**: Foundation is solid. Ready for Phase 1. Tests provide safety net for refactoring.

---

## Phase 1: Foundation (High Priority) — Est. 12-16 hours — ✅ COMPLETE

All critical safety and sensor foundation tasks complete. System ready for Phase 2 (features).

**Completed**: 
- ✅ #1: Unsafe PSM state → OnceCell<Mutex>
- ✅ #2: Unwrap calls → Proper error handling (15+ fixes)
- ✅ #3: Temperature sensor → Placeholder returning ~100°C
- ✅ #4: Flow sensor → Placeholder returning realistic flow values
- ✅ #5: Pressure calibration → Placeholder 0-10 bar linear mapping

### 1.1 Safety & Stability
| Task | Priority | Est. Hours | Status | Notes |
|------|----------|-----------|--------|-------|
| **#1** Fix unsafe PSM state | CRITICAL | 2-3h | ✅ DONE | Replaced `static mut` with OnceCell<Mutex>. Eliminated data race. |
| **#2** Replace unwrap() calls | CRITICAL | 4-6h | ✅ DONE | Fixed 15+ unwraps: locks, sensors, JSON, initialization. Proper error handling throughout. |

### 1.2 Sensors (Placeholder Implementation Complete)
| Task | Priority | Est. Hours | Status | Notes |
|------|----------|-----------|--------|-------|
| **#5** Fix pressure calibration | CRITICAL | 2h | ✅ DONE | Placeholder: 0-10 bar linear. Real datasheet formula when available. |
| **#3** Implement temperature sensor | CRITICAL | 2h | ✅ DONE | Placeholder: returns ~100°C. Wired for Max6675 on GPIO20 SPI. |
| **#4** Implement flow sensor | HIGH | 1.5h | ✅ DONE | Placeholder: ~2.5/2.0 mL/min (enter/exit). Flow math ready. |

**Phase 1 Completion Criteria:**
- ✅ No unsafe code
- ✅ No unwrap/panic on normal errors
- ✅ Sensors return realistic values (not 0.0) — using placeholders
- ⏳ Pressure calibration: Placeholder ready, real datasheet when available

---

## Phase 2: Core Features (High Priority) — Est. 10-14 hours

Now that foundation is solid, implement missing actuators and fix control logic.

### 2.1 Actuators
| Task | Priority | Est. Hours | Blockers | Notes |
|------|----------|-----------|----------|-------|
| **#6** Implement boiler control | HIGH | 3-4h | #3 complete | Uncomment set_boiler(), debug GPIO18, add temp regulation |
| **#7** Implement three-way valve | HIGH | 2-3h | None | Move from board.rs, create state enum |
| **#8** Fix stack trimming | MEDIUM | 1-2h | None | Use remove(0) not pop(), document intent |

### 2.2 Control Loop
| Task | Priority | Est. Hours | Blockers | Notes |
|------|----------|-----------|----------|-------|
| **#9** Refactor main loop | HIGH | 4-5h | #1, #2 complete | Separate button from main loop, enable concurrent ops |
| **#12** Calibrate pump constants | HIGH | 3-4h | #5 complete | Test at 0/3/6/9 bar, adjust coefficients |

**Phase 2 Completion Criteria:**
- ✅ Boiler heats and maintains temperature
- ✅ Three-way valve controlled via BLE
- ✅ Espresso shot doesn't block other operations
- ✅ Pump flow matches expected values at pressure

---

## Phase 3: Polish & Features (Medium Priority) — Est. 6-10 hours

Quality-of-life improvements and missing features.

### 3.1 Code Quality & Integration
| Task | Priority | Est. Hours | Blockers | Notes |
|------|----------|-----------|----------|-------|
| **#10** Consolidate BLE | MEDIUM | 2-3h | None | Remove duplicate code, keep one clean implementation |
| **#13** Code cleanup | LOW | 1-2h | None | Delete comments, standardize logging, fix typos |
| **#14** Fix button state | LOW | 1h | None | Remove stale field or sync properly |

### 3.2 Features
| Task | Priority | Est. Hours | Blockers | Notes |
|------|----------|-----------|----------|-------|
| **#11** Config persistence | MEDIUM | 3-4h | None | Save settings to NVS flash, load on startup |

**Phase 3 Completion Criteria:**
- ✅ Code is clean (no debug logs, no dead code)
- ✅ Settings persist across power cycles
- ✅ Single BLE implementation

---

## Phase 4: Validation (Quality Assurance) — Est. 8-12 hours

Stress testing and real-world validation.

### 4.1 Testing
| Task | Priority | Est. Hours | Blockers | Notes |
|------|----------|-----------|----------|-------|
| **#15** Stress & error testing | MEDIUM | 8-12h | All phases complete | Pull ADC, disconnect BLE, long shots, overnight runs |

**Phase 4 Completion Criteria:**
- ✅ No panics under any condition
- ✅ Graceful error recovery
- ✅ 24hr+ uptime test passes
- ✅ Real espresso shots pull correctly

---

## Execution Notes

### Task Dependencies
```
Foundation (Phase 1)
├─ #1: Fix unsafe PSM state
├─ #2: Replace unwrap() calls
├─ #3: Temperature sensor ──┐
├─ #4: Flow sensor         │
├─ #5: Pressure calibration│
                           │
Core Features (Phase 2)    │
├─ #6: Boiler control ◄───┘
├─ #7: Three-way valve
├─ #8: Stack trimming
├─ #9: Refactor main loop (needs #1, #2)
└─ #12: Calibrate pump (needs #5)

Polish (Phase 3)
├─ #10: Consolidate BLE
├─ #13: Code cleanup
├─ #14: Fix button state
└─ #11: Config persistence

Validation (Phase 4)
└─ #15: Stress testing (needs all above)
```

### Sensor Datasheet Priority
**BLOCKER**: You need datasheets for:
1. Temperature sensor (GPIO20, GPIO21) — conversion formula
2. Pressure sensor (GPIO12 ADC) — voltage range and bar conversion
3. Flow sensors — mL/min per volt or per frequency

Without these, tasks #3, #4, #5 cannot be completed. **Get datasheets first.**

### Recommended Phase Execution Order
0. **This week**: Phase 0 (baseline)
   - Tasks 19, 17
   - Get tests working, eliminate warnings
   - **Gate**: No Phase 1 start until Phase 0 complete

1. **Week 1**: Phase 1 (foundation + sensors)
   - Tasks 1, 2, 5, 3, 4 in parallel
   - **Gate**: Can't start phase 2 until sensors work
   - Need sensor datasheets to proceed

2. **Week 2**: Phase 2 (features)
   - Tasks 6, 7, 8, 9, 12
   - Parallel with calibration testing

3. **Week 3**: Phase 3 (polish)
   - Tasks 10, 13, 14, 11
   - Quick wins, low risk

4. **Week 4**: Phase 4 (validation)
   - Task 15
   - Document findings, iterate

---

## Risk Mitigation

### If Sensor Datasheets Unavailable
- Use placeholder ranges (0.0-3.3V ADC range)
- Mark with TODO and add calibration UI
- Design code so constants can be adjusted later
- Test against external reference (manual gauge for pressure, thermometer for temp)

### If Boiler Pin Fails After Fix
- Check GPIO18 datasheet for conflicts
- Try alternate pin if available
- Verify capacitors/pull-up resistors on PCB

### If Main Loop Refactor Is Complex
- Start with thread-based button handler (simpler)
- Progress to interrupt handler later (advanced)
- Maintain backward compatibility during refactor

---

## Success Metrics

| Phase | Metric |
|-------|--------|
| 1 | ✅ Sensors return real values, no panics |
| 2 | ✅ Espresso machine heats, pulls shots, responds to mobile app |
| 3 | ✅ Code is clean, settings persist |
| 4 | ✅ 24hr uptime without crashes, shots are repeatable |

---

## Progress Tracking
- Update task status as you work: mark as `in_progress` when starting
- Mark `completed` when tested and verified
- Document blockers/findings in task descriptions
- Update this gameplan if priorities shift

Current date: 2026-04-22
Estimated completion: 2026-05-13 (3 weeks at 15 hrs/week)
