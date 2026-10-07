# CCleaner Pro Plus Uygulaması Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task.

**Goal:** Build an interactive Turkish CCleaner Pro Plus desktop-style app prototype with safe sample-data flows.

**Architecture:** Static HTML, CSS, and JavaScript modules. One app shell switches among focused feature views. Feature descriptions and sample results live in separate data modules. A local Python HTTP server serves the UI; pytest and Playwright exercise real browser flows.

**Tech Stack:** HTML5, CSS, browser JavaScript modules, Python 3.13+, pytest, Playwright Python.

**Spec:** `docs/superpowers/specs/2026-10-08-ccleaner-pro-plus-app.md`

## Global Constraints

- UI copy is Turkish and `<html lang="tr">`.
- All scans, cleanup, driver/software updates, cloud results, and file recovery use labeled sample data only.
- No operation changes user files, installed software, drivers, or cloud accounts.
- No automatic third-party requests. A user-initiated link to official CCleaner support is permitted.
- Recuva and Speccy are separate Pro Plus companion apps.
- Prices and plan selection are outside the app UI.
- Runtime uses Python's standard `http.server`; no runtime packages.
- Test suite uses pytest and Playwright with an installed browser.
- Use semantic landmarks, visible keyboard focus, and 320px reflow.

## Review Focus

1. Scan cancellation or repeated clicks must not leave a stale “running” state; test cancellation and a second scan.
2. Cleanup/update/recovery failure must retain the user's selection and show a retry path; test one simulated failure per flow.
3. Mobile navigation must not cover content or create horizontal scroll; test widths 320 and 390.
4. Long Turkish labels must wrap inside cards and controls; test the longest supplied feature and device labels.
5. Exported Speccy report must contain only sample device data; test JSON fields and no browser profile/user data.

## File Map

- `src/index.html` — semantic shell and browser entry point.
- `src/styles.css` — design tokens, shell, cards, responsive breakpoints, focus and reduced-motion rules.
- `src/app.js` — navigation, safe demo state, delegated events, status announcements, persistence.
- `src/data/features.js` — Pro Plus feature labels and official feature-source mapping.
- `src/data/mock-device.js` — stable sample scan, driver, software, cloud, Recuva, and Speccy records.
- `tests/conftest.py` — local HTTP server and Playwright browser fixtures.
- `tests/test_app.py` — browser-level task, semantic, persistence, responsive, and safety contracts.
- `pyproject.toml` — pytest configuration and optional test dependencies.
- `README.md` — runtime and test commands, prototype safety limits.
- `docs/feature-map.md` — official-source feature-to-screen mapping and source dates.
- `docs/validation.md` — observed browser and differential test results.

## Task 1: Test Harness and App Shell

**Files:** `tests/conftest.py`, `tests/test_app.py`, `src/index.html`, `src/styles.css`, `src/app.js`, `pyproject.toml`

- [ ] Write failing tests for Turkish title/lang, landmarks, single `h1`, sample-data notice, left navigation, and initial Health Check view.
- [ ] Run the selected tests and confirm they fail because the app shell does not exist.
- [ ] Add the semantic shell, responsive navigation, view switching, and focus treatment.
- [ ] Run the shell tests in a real browser.

## Task 2: Health Check and Custom Clean

**Files:** `src/app.js`, `src/data/mock-device.js`, `tests/test_app.py`

- [ ] Add failing browser tests for four Health Check categories, scan progress/cancel, review selection, optimize result, Custom Clean selection, analysis results, cleanup completion, and retained-cookie exclusions.
- [ ] Run tests and confirm the expected missing-flow failures.
- [ ] Implement the Health Check and Custom Clean state transitions with deterministic sample data.
- [ ] Verify all operations remain in demo mode and are keyboard accessible.

## Task 3: Performance and Update Tools

**Files:** `src/app.js`, `src/data/features.js`, `src/data/mock-device.js`, `tests/test_app.py`

- [ ] Add failing tests for sleep/wake states, driver selection/skip/update/rollback messaging, software Outdated/Up-to-date tabs, selected updates, per-app result, and restart-required status.
- [ ] Run tests and confirm failures.
- [ ] Implement each flow with explicit progress, success, error, retry, and cancel states.
- [ ] Run the tool-flow tests and verify no automatic network request or real system action occurs.

## Task 4: Cloud Cleaning, Smart Cleaning, Recuva, and Speccy

**Files:** `src/app.js`, `src/data/mock-device.js`, `tests/test_app.py`

- [ ] Add failing tests for Google Drive/OneDrive filters, duplicate/large/old sample files, persisted Smart Cleaning settings, Recuva type/location/deep scan/recovery destination, and Speccy summary/export.
- [ ] Run tests and confirm failures.
- [ ] Implement all flows as separate app screens. Mark Recuva and Speccy as companion apps.
- [ ] Test that export contains only the mock fixture and recovery never writes to the host file system.

## Task 5: Hardening, Docs, and Differential Gate

**Files:** `src/styles.css`, `tests/test_app.py`, `README.md`, `docs/feature-map.md`, `docs/validation.md`

- [ ] Add failing tests for 320px/390px/1280px overflow, keyboard navigation, dialog focus/escape, long Turkish copy, reduced motion, and sample-only behavior.
- [ ] Run tests and confirm failures.
- [ ] Fix responsive, semantic, focus, reduced-motion, and localization issues.
- [ ] Write run/test docs and source-to-feature map.
- [ ] Run `pytest`, `ruff check .` if Python files are linted, and a fresh browser differential pass at desktop and mobile sizes.
- [ ] Record verified outcomes and any source/UI differences in `docs/validation.md`.
