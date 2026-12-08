# Implementation Plan: Rename The Adapter Test Names

## Overview

About 640 adapter test names, a census, renames only. A cited name is a
residual by default; a rename lands only on a clear win and moves every
citation in the same commit. Bodies, attributes and runtimes are untouched.
Non-adapter names follow in 019. ADR 0015 is the program; no ADR here.

**Measured outcome (owner-accepted rule).** A rename is kept only if the new
word list is the old one in the same order with only filler words (`test`,
`the`, `a`, `an`, `is`, `are`, `does`, `when`, `with`, `for`, `of`, `to`,
`returns`) or the module-redundant subject prefix removed; no synonyms, no
reordering, no abbreviation. Cited tests keep their names. Result: 35 kept
(15 unique), 602 residuals; adapters 637 -> 602. Verified by
`target/census/check_rule.py` (35 rows, 0 violations).

## Census

`speckit validate --offline --full` emits one line per name:

```
info <file> name.hard-to-describe [D-05]: name is hard to say or to spell <file>:L1
```

For each adapter finding record the test name, citation status and decision.
Groups: `subscription` 256, `config` 151, `rsync` 147, `lifecycle` 23, `ssh`
21, `serial` 17, `notifier` 12, other adapters 13.

Decision rules:

- **Cited** (a Gherkin `proved by` line or a spec/plan text): residual by
  default; rename only when the new name is clearly better, then requalify
  every citation.
- **Non-cited**: rename shorter without a vague word or abbreviation.
- A test that checks two behaviors may split only on a clear win.

## Gate

The gate is the 016 plan's (`doc/arch/sdd/016-census-and-resolve-the-sixty-module-shallow-findings-fold-a/plan.md`); the cited-rename check is the only extra.

## File Map

| File | Requirement |
| --- | --- |
| the adapter test modules the census names | FR-001 to FR-003 |
| `doc/arch/sdd/018-.../`, the feature file | FR-004 |

## Constitution

P-04 (wire untouched), P-06 (gate), P-09 (en-US), D-05 (names), D-12 (one
slice), ADR 0015 (program).

## Rollback

Revert a rename; the body is identical so the revert is mechanical.

## Open Decisions

The census settles each name; the cited residual default is fixed.

## Final Census

# Feature 018 adapter test-name census (final)

Detector: `speckit validate --offline --full` `name.hard-to-describe` under `src/adapters/`.
Rule: a kept new name is the old word list in the same order, minus only `test`, `the`, `a`,
`an`, `is`, `are`, `does`, `when`, `with`, `for`, `of`, `to`, `returns`, and the module prefix.
Every other rename is reverted. `residual` = still flagged. Only flagged names are in scope.

rows=637 kept=35 reverted=602 residual=1

| file:line | old | new | decision | residual |
|---|---|---|---|---|
| src/adapters/capability/registry.rs:159 | `record_then_peer_has` | `record_then_has` | reverted: cited name restored; citation untouched | no |
| src/adapters/capability/registry.rs:176 | `peer_has_unknown_peer` | `has_unknown_peer` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/capability/registry.rs:183 | `forget_peer_removes_state` | `forget_peer_clears` | reverted: cited name restored; citation untouched | no |
| src/adapters/capability/registry.rs:194 | `forget_unknown_peer_noop` | `forget_unknown_noop` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1294 | `lane_buffer_defaults_to_1024` | `lane_defaults_1024` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1301 | `lane_buffer_clamps_below_floor` | `lane_clamps_below` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1309 | `lane_buffer_clamps_above_cap` | `lane_clamps_above` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1317 | `mux_buffer_defaults_to_8192` | `mux_defaults_8192` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1324 | `max_subs_uri_cap_defaults_to_16` | `uri_cap_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1331 | `max_subs_uri_cap_floors_at_one` | `uri_cap_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1339 | `max_subs_total_defaults_to_1024` | `total_cap_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1346 | `max_subs_total_floors_at_one` | `total_cap_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1354 | `lag_policy_default_is_snapshot` | `lag_default_snapshot` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1361 | `lag_policy_default_parses_block_slow` | `parses_block_slow` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1369 | `lag_policy_default_parses_drop_oldest` | `parses_drop_oldest` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1377 | `lag_policy_default_parses_drop_newest` | `parses_drop_newest` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1385 | `lag_policy_default_falls_back_on_unknown` | `unknown_policy_defaults` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1394 | `bp_block_timeout_defaults_to_5000` | `block_timeout_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1401 | `bp_block_timeout_clamps_to_floor` | `block_timeout_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1409 | `filter_regex_max_defaults_to_1024` | `filter_regex_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1416 | `replay_window_bytes_defaults_to_1mib` | `replay_window_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1423 | `replay_window_bytes_clamps_to_floor` | `replay_window_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1438 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1444 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1459 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1474 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1485 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1500 | `test_ignores_negative_env_var` | `negative_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1520 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1526 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1541 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1556 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1567 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1586 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1592 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1607 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1622 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1633 | `test_zero_retries_is_valid` | `zero_retries_valid` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1639 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1658 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1664 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1679 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1694 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1705 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1724 | `test_uses_default_when_no_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1735 | `test_default_is_300_seconds` | `default_is_300s` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1740 | `test_uses_env_var` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1755 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1774 | `test_uses_param_true_when_provided` | `param_true_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1780 | `test_uses_param_false_when_provided` | `param_false_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1786 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1801 | `test_env_var_true_lowercase` | `env_true_lowercase` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1816 | `test_env_var_true_uppercase` | `env_true_uppercase` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1831 | `test_env_var_true_mixed_case` | `mixed_case_true` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1846 | `test_env_var_one` | `env_one_true` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1861 | `test_env_var_false_lowercase` | `env_false_lowercase` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1876 | `test_env_var_zero` | `env_zero_false` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1891 | `test_env_var_random_value_is_false` | `random_is_false` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1907 | `test_default_is_true` | `default_is_true` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1922 | `test_plain_number_is_bytes` | `plain_number_bytes` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1968 | `test_empty_is_none` | `empty_is_none` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1974 | `test_invalid_is_none` | `invalid_is_none` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1980 | `test_zero_is_valid` | `zero_is_valid` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:1990 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:1996 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2007 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2018 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2027 | `test_default_is_600_seconds` | `default_is_600s` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2032 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2047 | `test_uses_param_when_provided` | `param_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2053 | `test_param_takes_priority_over_env` | `param_beats_env` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2064 | `test_uses_env_var_when_no_param` | `env_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2075 | `test_uses_default_when_no_param_or_env` | `default_used` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2084 | `test_default_is_10mb` | `default_is_10mb` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2089 | `test_ignores_invalid_param` | `invalid_param_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2095 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2110 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2119 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2130 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2141 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2152 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2163 | `test_constants_are_consistent` | `constants_consistent` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2176 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2185 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2196 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2207 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2218 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2229 | `test_constants_are_consistent` | `constants_consistent` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2242 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2251 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2262 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2273 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2284 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2295 | `test_constants_are_consistent` | `constants_consistent` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2308 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2317 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2328 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2339 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2350 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2361 | `test_constants_are_consistent` | `constants_consistent` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2375 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2384 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2395 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2406 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2417 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2428 | `test_constants_are_consistent` | `constants_consistent` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2441 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2450 | `test_uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2461 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2472 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2483 | `test_ignores_invalid_env_var` | `invalid_env_ignored` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2498 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2507 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2518 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2533 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2542 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2553 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2568 | `defaults_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2576 | `uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2587 | `zero_disables_the_cooldown` | `zero_disables_cooldown` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2598 | `above_cap_clamps_down` | `cap_clamps_down` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2609 | `invalid_value_falls_back_to_default` | `invalid_falls_back` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2631 | `defaults_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2639 | `parses_bare_integer_bytes` | `bare_integer_bytes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2661 | `zero_disables_the_cap` | `zero_disables_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2672 | `below_floor_clamps_up` | `floor_clamps_up` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2683 | `above_cap_clamps_down` | `cap_clamps_down` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2694 | `unknown_suffix_falls_back_to_default` | `unknown_suffix_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2718 | `defaults_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2726 | `uses_env_var_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2737 | `zero_ships_per_write` | `zero_ships` | reverted: bound 'per write' lost | no |
| src/adapters/config/internal/mod.rs:2748 | `above_cap_clamps_down` | `cap_clamps_down` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2759 | `invalid_value_falls_back_to_default` | `invalid_falls_back` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2781 | `default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2789 | `parses_bare_integer_bytes` | `bare_integer_bytes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2800 | `parses_decimal_kilobyte_suffix` | `decimal_kilobyte_suffix` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2811 | `parses_binary_kib_suffix` | `binary_kib_suffix` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2822 | `zero_disables_byte_threshold` | `zero_disables_threshold` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2833 | `below_floor_clamps_up` | `floor_clamps_up` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2844 | `above_cap_clamps_down` | `cap_clamps_down` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2855 | `unknown_suffix_falls_back_to_default` | `unknown_suffix_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2879 | `test_default_when_env_unset` | `env_unset_default` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2888 | `test_uses_env_when_in_range` | `env_in_range` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2899 | `test_clamps_to_floor` | `clamps_to_floor` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2910 | `test_clamps_to_cap` | `clamps_to_cap` | kept: only filler/module prefix removed | no |
| src/adapters/config/internal/mod.rs:2921 | `test_invalid_value_falls_back_to_default` | `invalid_falls_back` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2936 | `defaults_to_false_when_unset` | `defaults_to_false` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2944 | `truthy_values_enable_relay` | `truthy_enables` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2956 | `falsy_values_leave_relay_disabled` | `falsy_disables` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2971 | `inline_relay_truthy_matches_existing_convention` | `truthy_matches_convention` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2985 | `defaults_to_32k_when_unset` | `defaults_to_32k` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:2996 | `parses_valid_bytesize_64k` | `parses_64k` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:3008 | `clamps_low_value_to_floor` | `low_clamps_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:3019 | `clamps_high_value_to_ceiling` | `high_clamps_ceiling` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/config/internal/mod.rs:3030 | `unparseable_falls_back_to_default` | `unparseable_defaults` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/connect_flight/mod.rs:208 | `leader_publishes_session_to_a_waiting_follower` | `leader_publishes_session` | reverted: cited name restored; citation untouched | no |
| src/adapters/connect_flight/mod.rs:229 | `leader_publishes_error_to_every_follower` | `leader_publishes_error` | reverted: cited name restored; citation untouched | no |
| src/adapters/connect_flight/mod.rs:256 | `a_dropped_leader_releases_the_slot` | `dropped_leader_releases` | reverted: cited name restored; citation untouched | no |
| src/adapters/connect_flight/mod.rs:271 | `a_dropped_leader_wakes_a_waiting_follower_with_cancelled` | `dropped_leader_cancels` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/connect_flight/mod.rs:293 | `completed_flight_leaves_the_map_empty` | `completed_flight_empties` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/connect_flight/mod.rs:304 | `different_identities_lead_independently` | `distinct_identities_lead` | reverted: condition 'independently' lost | no |
| src/adapters/lifecycle/leak_risk.rs:73 | `leak_risk_alert_eq_is_field_wise` | `alert_eq_fields` | reverted: cited name restored; citation untouched | no |
| src/adapters/lifecycle/leak_risk.rs:85 | `alert_canonical_uri_emits_canonical_form` | `alert_uri_canonical` | reverted: cited name restored; citation untouched | no |
| src/adapters/lifecycle/leak_watcher.rs:336 | `classify_returns_none_when_release_when_no_subs_set` | `release_policy_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:345 | `classify_returns_warn_when_owned_past_threshold` | `past_warn_threshold` | reverted: cited name restored; citation untouched | no |
| src/adapters/lifecycle/leak_watcher.rs:353 | `classify_returns_kill_when_owned_past_kill_threshold` | `past_kill_threshold` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:360 | `classify_skips_observed_resources` | `classify_skips_observed` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:366 | `classify_skips_releasing_resources` | `classify_skips_releasing` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:372 | `classify_skips_below_warn_threshold` | `skips_below_warn` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:378 | `classify_kill_threshold_zero_disables_kill_phase` | `zero_kill_disables` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:385 | `leak_watcher_config_default_values` | `config_default_values` | kept: only filler/module prefix removed | no |
| src/adapters/lifecycle/leak_watcher.rs:399 | `watcher_emits_warn_when_resource_stays_owned` | `owned_resource_warns` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:429 | `watcher_does_not_emit_when_release_when_no_subs_set` | `release_policy_silent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:461 | `watcher_zero_warn_disables_loop` | `zero_warn_disables` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:483 | `leak_broadcast_capacity_is_documented` | `capacity_documented` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:488 | `classify_kill_takes_priority_over_warn` | `kill_beats_warn` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:496 | `classify_age_at_exact_warn_threshold_fires` | `warn_threshold_inclusive` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:504 | `classify_age_at_exact_kill_threshold_fires` | `kill_threshold_inclusive` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:511 | `classify_returns_none_when_resource_has_one_subscriber` | `subscribed_resource_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:522 | `probe_current_alerts_reflects_active_warning` | `alerts_reflect_warning` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:566 | `probe_alert_for_unknown_uri_returns_none` | `unknown_uri_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:598 | `probe_alert_drops_when_resource_subscribed` | `subscribing_drops_alert` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:650 | `watcher_clone_and_probe_dyn_safety_compile_checks` | `watcher_dyn_safe` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/lifecycle/leak_watcher.rs:662 | `watcher_fires_kill_after_kill_threshold_and_force_closes` | `kill_threshold_closes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:324 | `new_peer_table_starts_empty` | `new_table_empty` | reverted: cited name restored; citation untouched | no |
| src/adapters/notifier/rmcp_peer.rs:336 | `peer_key_eq_and_hash_distinguishes_variants` | `key_variants_differ` | reverted: cited name restored; citation untouched | no |
| src/adapters/notifier/rmcp_peer.rs:348 | `drop_by_id_clears_both_maps` | `drop_clears_maps` | reverted: cited name restored; citation untouched | no |
| src/adapters/notifier/rmcp_peer.rs:363 | `_assert_send_sync` | `_is_send_sync` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:366 | `rmcp_notifier_is_send_sync` | `notifier_send_sync` | kept: only filler/module prefix removed | no |
| src/adapters/notifier/rmcp_peer.rs:371 | `rmcp_notifier_compiles_as_notifier_port` | `notifier_implements_port` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:381 | `notify_unknown_peer_returns_ok_silently` | `notify_unknown_ok` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:394 | `notify_ssh_output_unknown_peer_returns_ok_silently` | `unknown_output_ok` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:414 | `notify_ssh_output_returns_oversize_when_payload_exceeds_cap` | `oversize_over_cap` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/notifier/rmcp_peer.rs:466 | `inline_payload_params_shape_matches_adr0012` | `payload_matches_adr0012` | reverted: cited name restored; citation untouched | no |
| src/adapters/notifier/rmcp_peer.rs:490 | `inline_payload_params_known_answers` | `payload_known_answers` | reverted: cited name restored; citation untouched | no |
| src/adapters/notifier/rmcp_peer_handle.rs:133 | `_assert_peer_handle_dyn_safe` | `_dyn_safe` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/blocks.rs:391 | `max_chunk_matches_openrsync_extern_h` | `max_chunk_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/blocks.rs:397 | `csum_length_phase2_matches_openrsync_extern_h` | `phase2_length_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/blocks.rs:403 | `empty_blockset_is_whole_file` | `empty_blockset_whole` | reverted: object 'whole file' lost | no |
| src/adapters/rsync/wire/blocks.rs:411 | `read_blockset_count_zero_round_trips` | `count_zero_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/blocks.rs:435 | `read_blockset_with_two_blocks_decodes_each` | `two_blocks_decode` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/blocks.rs:489 | `read_blockset_rejects_remainder_ge_block_len` | `rejects_remainder` | reverted: condition 'remainder ge block len' lost | no |
| src/adapters/rsync/wire/blocks.rs:509 | `read_blockset_rejects_invalid_strong_len` | `rejects_strong_len` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/blocks.rs:529 | `write_blockset_header_emits_four_le_u32` | `header_emits_four` | reverted: number 'four' and type 'le u32' lost | no |
| src/adapters/rsync/wire/blocks.rs:558 | `block_sig_value_type_is_copy` | `sig_is_copy` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1913 | `flist_flag_bits_match_openrsync` | `flags_match_openrsync` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1925 | `mode_predicates_route_canonical_bits` | `predicates_route_bits` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1935 | `posix_path_bytes_replaces_backslashes` | `backslashes_replaced` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1941 | `path_has_backtrack_table` | `path_has_backtrack` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1952 | `round_trip_two_regular_files` | `files_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:1990 | `round_trip_directory_and_files` | `directory_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2030 | `round_trip_symlink_with_preserve_links` | `symlink_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2060 | `round_trip_with_uid_gid_preservation` | `ids_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2095 | `empty_flist_round_trips_to_empty_vec` | `empty_flist_round_trips` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2125 | `large_size_round_trips_via_long_varint` | `large_size_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2156 | `top_level_flag_round_trips` | `flag_round_trip` | reverted: bound 'top level' lost | no |
| src/adapters/rsync/wire/flist.rs:2189 | `recv_rejects_absolute_pathname` | `absolute_path_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2222 | `recv_rejects_backtracking_pathname` | `backtracking_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2253 | `send_total_size_accumulates_for_regular_files` | `total_size_accumulates` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2276 | `gen_flist_local_walks_simple_tree` | `walk_simple_tree` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2310 | `gen_flist_local_rejects_non_directory_root` | `file_root_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2321 | `gen_flist_preserve_preserves_real_mode_when_perms_set` | `preserve_keeps_mode` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2356 | `gen_flist_preserve_zeroes_mtime_when_preserve_unset` | `zero_mtime_unset` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2376 | `gen_flist_filtered_drops_excluded_files` | `excluded_files_dropped` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2401 | `gen_flist_filtered_include_overrides_exclude` | `include_beats_exclude` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2426 | `gen_flist_filtered_none_keeps_all_entries` | `unfiltered_keeps_all` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2452 | `xmit_extended_flag_constants_match_upstream_rsync` | `extended_flags_match` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2463 | `varint_encoder_matches_upstream_byte_table` | `varint_encoder_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2481 | `varlong_encoder_matches_upstream_byte_table` | `varlong_encoder_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2495 | `varint_round_trip_table` | `varint_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2529 | `varlong_round_trip_table` | `varlong_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2559 | `proto31_top_level_dot_entry_matches_canonical_byte_shape` | `dot_entry_matches` | reverted: condition 'canonical byte shape' lost | no |
| src/adapters/rsync/wire/flist.rs:2604 | `proto31_round_trip_regular_file_matches_size_via_varlong` | `size_round_trip_varlong` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2628 | `proto27_round_trip_keeps_legacy_8bit_flag_shape` | `legacy_flags_kept` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2662 | `recv_flist_consumes_xmit_mod_nsec_at_proto31` | `consumes_mod_nsec` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/flist.rs:2708 | `recv_flist_treats_io_error_endlist_as_terminator` | `io_endlist_terminates` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:331 | `hash_fast_empty_buffer_is_zero` | `fast_empty_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:336 | `hash_fast_single_byte_zero_is_zero` | `fast_single_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:341 | `hash_fast_single_byte_one` | `fast_single_one` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:347 | `hash_fast_known_short_buffer` | `fast_known_short` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:370 | `hash_fast_handles_high_bit_bytes_with_sign_extension` | `high_bit_sign_extension` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:384 | `hash_fast_block_path_matches_tail_path` | `block_matches_tail` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:399 | `hash_slow_into_writes_16_bytes` | `slow_writes_16` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:409 | `hash_slow_into_is_seed_dependent` | `slow_seed_dependent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:418 | `hash_slow_into_seed_is_le_bytes` | `slow_le_seed` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:434 | `file_hasher_round_trip` | `hasher_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:449 | `file_hasher_seed_zero_matches_streaming_md4_with_zero_prefix` | `zero_seed_md4` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:461 | `file_hasher_for_protocol_31_uses_md5_no_seed` | `proto31_uses_md5` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/hash.rs:477 | `file_hasher_for_protocol_27_falls_back_to_md4_with_seed` | `proto27_seeded_md4` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:495 | `file_hasher_md5_plain_ignores_seed` | `md5_ignores_seed` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/hash.rs:512 | `hash_split_round_trips_with_combine` | `split_round_trips` | reverted: counterpart 'combine' lost | no |
| src/adapters/rsync/wire/hash.rs:531 | `hash_roll_matches_hash_fast_after_one_step` | `roll_matches_fast` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:559 | `hash_roll_no_in_byte_only_removes` | `roll_removes_only` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:575 | `hash_roll_handles_high_bit_bytes_with_sign_extension` | `roll_sign_extension` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/hash.rs:590 | `file_hasher_for_protocol_30_uses_md5` | `proto30_uses_md5` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/hash.rs:604 | `file_hasher_known_answers` | `hasher_known_answers` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:689 | `mplex_base_constant_matches_openrsync` | `mplex_base_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:695 | `tag_roundtrip_known_values` | `tag_round_trip` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:748 | `wire_table_round_trips_every_known_tag` | `wire_table_round_trips` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:775 | `tag_wire_bytes_match_rsync_h` | `tag_bytes_match` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:799 | `tag_unknown_preserves_byte` | `unknown_tag_kept` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:806 | `fatal_predicate_matches_only_known_fatal` | `fatal_matches_known` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:817 | `advisory_predicate_matches_only_log_levels` | `advisory_matches_logs` | reverted: cited name restored; citation untouched | no |
| src/adapters/rsync/wire/io.rs:829 | `unframed_round_trip_when_mplex_disabled` | `unframed_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:847 | `data_frame_round_trip_when_mplex_enabled` | `frame_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:865 | `read_buf_demuxes_advisory_frames_transparently` | `demuxes_advisory_frames` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:888 | `read_buf_propagates_fatal_frame` | `propagates_fatal_frame` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:910 | `frame_aggregation_across_partial_reads` | `aggregates_partial_reads` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:937 | `oversized_oob_frame_errors` | `oversized_oob_errors` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:963 | `read_frame_propagates_eof_as_protocol_error` | `eof_protocol_error` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:976 | `write_int_then_read_int_round_trips` | `int_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:991 | `write_byte_then_read_byte_round_trips` | `byte_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/io.rs:1006 | `captured_real_rsync_handshake_bytes_decode_cleanly` | `real_handshake_decodes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:769 | `block_hashtable_buckets_collisions_into_single_slot` | `collisions_share_bucket` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:800 | `block_hashtable_lookup_empty_for_unknown_rolling` | `unknown_rolling_misses` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:879 | `identical_files_emit_only_match_tokens` | `identical_match_only` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:903 | `appended_bytes_emit_match_tokens_then_literal` | `appended_match_literal` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:938 | `prepended_bytes_emit_literal_then_match_tokens` | `literal_then_match` | reverted: condition 'prepended' lost | no |
| src/adapters/rsync/wire/match_.rs:970 | `file_smaller_than_block_len_emits_single_literal` | `small_file_literal` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:998 | `empty_blockset_returns_protocol_error` | `empty_blockset_errors` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:1017 | `proto_31_uses_md5_trailer_no_seed` | `proto31_md5_trailer` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/match_.rs:1035 | `middle_modification_emits_split_match_literal_match` | `middle_split_match` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1031 | `start_session_returns_being_implemented_error_when_unwired` | `session_unimplemented` | reverted: outcome 'being implemented error' lost | no |
| src/adapters/rsync/wire/mod.rs:1045 | `recv_event_returns_none_for_unknown_id` | `unknown_event_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1053 | `close_is_idempotent_ok` | `close_idempotent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1060 | `cmdline_push_no_preserve_no_delete_matches_baseline` | `push_baseline_cmdline` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1069 | `cmdline_push_with_perms_and_times_appends_pt_flags` | `push_pt_flags` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1087 | `cmdline_push_with_full_archive_minus_devices_emits_lptgo` | `push_emits_lptgo` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1096 | `cmdline_push_with_delete_inserts_long_flag` | `push_inserts_delete` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1105 | `cmdline_pull_appends_trailing_slash_when_missing` | `pull_appends_slash` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1114 | `cmdline_pull_with_delete_and_perms_emits_combined_flags` | `pull_combines_flags` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1141 | `cmdline_push_with_dry_run_bundles_n_into_short_flags` | `dry_bundles_n` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1153 | `cmdline_pull_with_dry_run_bundles_n_into_short_flags` | `pull_bundles_n` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/mod.rs:1165 | `cmdline_push_with_dry_run_and_delete_emits_both_flags` | `dry_run_delete` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/ndx.rs:300 | `ndx_state_default_matches_upstream_initialisation` | `state_default_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/ndx.rs:307 | `ndx_done_round_trips_as_single_zero_byte` | `done_zero_byte` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/ndx.rs:328 | `ndx_first_positive_index_round_trips_through_diff` | `first_index_round_trips` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/ndx.rs:352 | `ndx_ascending_positive_sequence_round_trips` | `ascending_round_trips` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/ndx.rs:377 | `ndx_proto_below_30_falls_back_to_plain_read_int` | `below_30_int` | reverted: outcome 'plain read int' lost | no |
| src/adapters/rsync/wire/receiver.rs:1457 | `iflags_layout_matches_upstream_constants` | `iflags_match_upstream` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1470 | `sort_entries_matches_real_rsync_indices_for_pull_fixture` | `sort_matches_indices` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1495 | `tempfile_for_uses_sibling_directory` | `tempfile_uses_sibling` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1505 | `tempfile_for_relative_path_lands_in_cwd` | `relative_tempfile_cwd` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1515 | `tempfile_for_partial_uses_deterministic_suffix` | `partial_tempfile_suffix` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1527 | `tempfile_for_partial_is_stable_across_calls` | `partial_tempfile_stable` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1535 | `write_null_sum_emits_four_zero_u32` | `null_sum_zeros` | reverted: number 'four' and type 'u32' lost | no |
| src/adapters/rsync/wire/receiver.rs:1552 | `next_token_decodes_literal_match_eof` | `token_decodes_literal` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1585 | `consume_token_stream_round_trips_literal_only_payload` | `literal_round_trips` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1629 | `consume_token_stream_rejects_match_token` | `stream_rejects_match` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1653 | `consume_token_stream_rejects_digest_mismatch` | `rejects_digest_mismatch` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1685 | `apply_file_attrs_chmods_when_preserve_perms_set` | `chmods_preserved_perms` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1708 | `apply_file_attrs_skips_chmod_when_preserve_perms_unset` | `no_chmod_unset` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1723 | `build_keep_set_collapses_root_dot_to_dst_root` | `root_dot_collapses` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1742 | `delete_extras_removes_files_not_in_flist_set` | `extras_remove_missing` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1779 | `delete_extras_removes_empty_dirs_outside_flist` | `empty_dirs_removed` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1807 | `apply_post_attrs_creates_symlinks` | `attrs_create_symlinks` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1847 | `write_literal_sparse_round_trips_nonzero_payload` | `sparse_round_trips` | reverted: condition 'nonzero payload' lost | no |
| src/adapters/rsync/wire/receiver.rs:1872 | `write_literal_sparse_seeks_past_long_zero_run` | `sparse_seeks_past` | reverted: condition 'long zero run' lost | no |
| src/adapters/rsync/wire/receiver.rs:1914 | `write_literal_sparse_writes_short_zero_run_verbatim` | `zero_run_verbatim` | reverted: condition 'short' and outcome 'verbatim' lost | no |
| src/adapters/rsync/wire/receiver.rs:1940 | `cleanup_failed_tempfile_unlinks_when_not_partial` | `failed_tempfile_unlinked` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/receiver.rs:1951 | `cleanup_failed_tempfile_preserves_when_partial` | `tempfile_preserved` | reverted: condition 'failed/partial' lost | no |
| src/adapters/rsync/wire/receiver.rs:1970 | `finalize_sparse_length_sets_expected_size` | `finalize_sets_size` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/sender.rs:744 | `round_trip_one_small_file` | `small_file_round_trips` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/sender.rs:885 | `invalid_negative_index_errors` | `negative_index_errors` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/sender.rs:936 | `block_match_path_drives_matcher_without_protocol_error` | `match_drives_matcher` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/sender.rs:1049 | `itemize_only_frame_does_not_consume_blockset_bytes` | `itemize_skips_blockset` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/sender.rs:1217 | `null_sum_with_strong_len_zero_is_accepted` | `zero_len_accepted` | reverted: condition 'strong len zero' lost | no |
| src/adapters/rsync/wire/sender.rs:1254 | `dry_run_transfer_frame_skips_blockset_and_tokens` | `dry_skips_transfer` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:330 | `session_default_zero_initialised` | `session_default_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:345 | `protocol_constants_are_in_range` | `protocol_range_valid` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:357 | `protocol_supported_matches_openrsync_floor` | `supported_matches_floor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:379 | `compat_extra_bytes_table` | `compat_extra_table` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:391 | `handshake_succeeds_against_v31_server_no_compat_flags` | `v31_handshake_ok` | reverted: condition 'no compat flags' lost | no |
| src/adapters/rsync/wire/session.rs:427 | `handshake_drains_multibyte_compat_flags` | `drains_multibyte_flags` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:450 | `handshake_rejects_pre_v27_remote` | `rejects_pre_v27` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:472 | `handshake_eof_mid_read_is_protocol_error` | `mid_read_eof` | reverted: outcome 'protocol error' lost | no |
| src/adapters/rsync/wire/session.rs:483 | `handshake_succeeds_against_v32_server` | `handshake_v32_ok` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/session.rs:501 | `handshake_downgrades_to_v31_against_legacy_server` | `downgrades_to_v31` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/tokens.rs:202 | `whole_file_path_emits_literal_then_eof_then_md4` | `whole_literal_eof` | reverted: outcome order and 'md4' lost | no |
| src/adapters/rsync/wire/tokens.rs:249 | `whole_file_path_chunks_at_max_chunk` | `chunks_at_max` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/tokens.rs:305 | `empty_file_emits_only_eof_then_md4` | `empty_emits_eof` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/tokens.rs:338 | `whole_file_path_proto_31_emits_md5_no_seed_trailer` | `proto31_plain_md5` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/rsync/wire/tokens.rs:384 | `block_match_path_returns_slice4_error` | `match_returns_slice4` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/serial/state.rs:827 | `config_new_sets_8n1_defaults` | `config_defaults_8n1` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:837 | `data_bits_outside_5_to_8_is_rejected` | `data_bits_rejected` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:847 | `data_bits_try_from_maps_every_accepted_width` | `widths_all_map` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:869 | `parity_parser_accepts_short_and_long_forms` | `parity_accepts_forms` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:878 | `flow_control_parser_accepts_aliases` | `flow_accepts_aliases` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/serial/state.rs:894 | `stop_bits_parser_round_trips` | `stop_bits_round` | reverted: 'round trip' lost | no |
| src/adapters/serial/state.rs:909 | `peer_cursor_defaults_to_zero_for_unknown_pair` | `unknown_cursor_zero` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:915 | `advance_peer_cursor_is_monotonic_max` | `advance_cursor_monotonic` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:926 | `serial_flush_shares_chunks_sync` | `flush_shares_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:931 | `serial_flush_shares_chunks` | `flush_shares_chunks` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:942 | `serial_cursor_is_compensated_on_truncation` | `truncate_fixes_cursor` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:953 | `clear_peer_cursors_only_drops_matching_uri` | `clear_spares_uris` | reverted: condition 'only matching' lost; 'spares' vague | no |
| src/adapters/serial/state.rs:1052 | `serial_close_delivers_then_closes_the_lane_sync` | `close_flushes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:1057 | `serial_close_delivers_then_closes_the_lane` | `close_flushes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/serial/state.rs:1067 | `serial_reader_eof_delivers_then_closes_the_lane_sync` | `eof_flushes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/serial/state.rs:1072 | `serial_reader_eof_delivers_then_closes_the_lane` | `eof_flushes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/serial/state.rs:1082 | `close_then_reader_exit_emits_one_terminal` | `single_terminal_close` | reverted: condition 'reader exit' lost | no |
| src/adapters/ssh/internal/command.rs:244 | `deadline_covers_channel_open_and_exec` | `deadline_covers_both` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command.rs:268 | `bounded_open_returns_the_channel_inside_the_deadline` | `open_meets_deadline` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command.rs:276 | `bounded_open_propagates_the_open_error` | `open_propagates_error` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/command.rs:290 | `exhaustion_reasons_are_transient` | `exhaustion_is_transient` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command.rs:310 | `other_reasons_and_errors_are_not_transient` | `other_errors_permanent` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command.rs:331 | `backoff_starts_at_100ms_and_caps_at_one_second` | `backoff_bounded` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command_async.rs:737 | `command_completion_delivers_the_pending_bytes_then_closes_the_lane_sync` | `completion_flushes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command_async.rs:742 | `command_completion_delivers_the_pending_bytes_then_closes_the_lane` | `completion_flushes` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command_async.rs:758 | `command_cancel_delivers_the_pending_bytes_then_closes_the_lane_sync` | `cancel_flushes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/command_async.rs:763 | `command_cancel_delivers_the_pending_bytes_then_closes_the_lane` | `cancel_flushes` | reverted: cited-family sibling reverted | no |
| src/adapters/ssh/internal/shell.rs:211 | `test_max_shells_is_reasonable` | `shell_cap_reasonable` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:232 | `test_history_arc_swap_is_lock_free` | `history_lock_free` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:251 | `test_running_shell_new_has_lock_free_state` | `shell_state_lock_free` | reverted: cited name restored; citation untouched | no |
| src/adapters/ssh/internal/shell.rs:272 | `test_write_request_data_carries_bytes` | `write_carries_bytes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:281 | `test_write_request_close_variant` | `write_close_variant` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:290 | `test_input_mpsc_routes_to_writer_task` | `input_mpsc_routes` | reverted: destination 'writer task' lost | no |
| src/adapters/ssh/internal/shell.rs:312 | `test_data_notify_wakes_waiters` | `notify_wakes_waiters` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:331 | `test_now_ms_is_monotonically_increasing_or_equal` | `now_ms_monotonic` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:342 | `test_default_is_empty` | `default_is_empty` | kept: only filler/module prefix removed | no |
| src/adapters/ssh/internal/shell.rs:348 | `test_clone_shares_underlying_bytes` | `clone_shares_bytes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/ssh/internal/shell.rs:357 | `snapshot_shares_chunks_sync` | `snapshot_shares_chunks_sync` | reverted: cited name restored; citation untouched | yes |
| src/adapters/subscription/channel_mux.rs:387 | `empty_mux_reports_zero_lanes` | `empty_mux_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:393 | `register_lane_increments_count` | `register_increments` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:401 | `unregister_lane_decrements_count` | `unregister_decrements` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:411 | `round_robin_drain_alternates_lanes` | `drain_alternates_lanes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:461 | `aggregate_stats_increments_on_forward` | `forward_increments_stats` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:497 | `ordering_within_a_lane_is_preserved` | `lane_order_preserved` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:532 | `concurrent_lane_add_during_drain_does_not_panic` | `add_during_drain` | reverted: outcome 'does not panic' lost | no |
| src/adapters/subscription/channel_mux.rs:559 | `aggregate_stats_default_when_no_lanes` | `stats_default_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:577 | `replay_reaches_the_consumer_sync` | `replay_delivered_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/channel_mux.rs:582 | `replay_reaches_the_consumer` | `replay_delivered` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/channel_mux.rs:632 | `closed_lane_sender_is_evicted_without_spinning` | `closed_lane_evicted` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:674 | `lane_registered_while_mux_parked_on_silent_lane_drains_promptly` | `parked_mux_wakes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/channel_mux.rs:703 | `no_composition_task_outlives_the_composition_sync` | `task_cleanup_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/channel_mux.rs:708 | `no_composition_task_outlives_the_composition` | `no_task_outlives` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/flush_state.rs:63 | `take_reports_nothing_on_a_clean_state` | `clean_take_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/flush_state.rs:69 | `add_accumulates_and_marks_dirty` | `add_accumulates` | reverted: outcome 'marks dirty' lost | no |
| src/adapters/subscription/flush_state.rs:78 | `zero_add_still_marks_dirty` | `zero_add_dirty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/flush_state.rs:85 | `mark_dirty_alone_is_pending_work` | `dirty_is_pending` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/flush_state.rs:92 | `concurrent_take_and_add_lose_no_byte` | `concurrent_take_add` | reverted: outcome 'lose no byte' lost | no |
| src/adapters/subscription/lane_bridge.rs:881 | `compose_returns_none_when_inline_push_off` | `off_composes_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:897 | `compose_returns_payload_when_inline_push_on` | `on_composes_payload` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:917 | `seq_monotonic_per_lane` | `seq_monotonic` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:945 | `cursor_monotonic_per_lane` | `cursor_monotonic` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:973 | `multi_fragment_write_reserves_contiguous_non_overlapping_seq` | `contiguous_seq_reserved` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1002 | `inline_writes_are_minted_in_producer_order` | `producer_order_kept` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1030 | `back_to_back_inline_writes_delivered_in_seq_order` | `back_to_back` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1074 | `inline_burst_is_coalesced_sync` | `burst_coalesced_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1079 | `inline_burst_is_coalesced` | `burst_coalesced` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1110 | `coalesced_fragments_keep_seq_and_cursor_monotonic_sync` | `coalesced_ordered_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1115 | `coalesced_fragments_keep_seq_and_cursor_monotonic` | `coalesced_keeps_monotonic` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1146 | `inline_coalesce_zero_ships_per_write_sync` | `zero_coalesce_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1151 | `inline_coalesce_zero_ships_per_write` | `zero_coalesce_ships` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1168 | `closed_inline_channel_is_replaced_on_next_dispatch` | `closed_channel_replaced` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1189 | `inline_max_zero_still_coalesces` | `zero_max_coalesces` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1218 | `legacy_notify_records_the_delivered_byte_count_sync` | `notify_records_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1223 | `legacy_notify_records_the_delivered_byte_count` | `notify_records_bytes` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1244 | `notify_lanes_inline_path_calls_notify_ssh_output_alongside_legacy` | `inline_notifies_output` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1271 | `notify_lanes_legacy_path_unchanged_when_inline_off` | `legacy_unchanged_off` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1288 | `notify_lanes_inline_split_fragments` | `inline_splits_fragments` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1313 | `notify_lanes_text_uri_utf8_safe_split` | `utf8_safe_split` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1336 | `inline_events_and_bytes_counters_increment` | `inline_counters_increment` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1361 | `notify_lanes_fires_both_legacy_and_inline_on_opt_in` | `opt_in_both` | reverted: outcome 'fires' and 'both' stand-in lost | no |
| src/adapters/subscription/lane_bridge.rs:1384 | `paused_lane_receives_no_delivery_until_resume_sync` | `paused_silent_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1389 | `paused_lane_receives_no_delivery_until_resume` | `paused_silent` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1419 | `pause_does_not_gate_another_lane_on_the_same_uri_sync` | `pause_spares_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1424 | `pause_does_not_gate_another_lane_on_the_same_uri` | `pause_spares` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1440 | `resume_of_a_running_lane_sends_no_extra_notification_sync` | `running_resume_silent_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1445 | `resume_of_a_running_lane_sends_no_extra_notification` | `running_resume_silent` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1460 | `resume_after_a_quiet_pause_sends_exactly_one_notification_sync` | `quiet_resume_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1465 | `resume_after_a_quiet_pause_sends_exactly_one_notification` | `quiet_resume_one` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1477 | `paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap_sync` | `paused_monotonic_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1482 | `paused_inline_lane_keeps_cursor_and_seq_monotonic_across_the_gap` | `paused_keeps_monotonic` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1509 | `paused_lane_counters_do_not_advance` | `paused_counters_frozen` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1535 | `paused_lane_inline_only_path_is_gated_sync` | `inline_gated_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1540 | `paused_lane_inline_only_path_is_gated` | `inline_gated` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1557 | `paused_lane_enqueues_no_inline_dispatch_sync` | `paused_enqueues_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1562 | `paused_lane_enqueues_no_inline_dispatch` | `paused_enqueues_nothing` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1601 | `queued_inline_bytes_are_dropped_when_the_lane_is_paused_sync` | `queued_dropped_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1606 | `queued_inline_bytes_are_dropped_when_the_lane_is_paused` | `queued_bytes_dropped` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/lane_bridge.rs:1634 | `pause_unknown_lane_returns_sub_not_found_sync` | `pause_not_found_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1639 | `pause_unknown_lane_returns_sub_not_found` | `pause_unknown_lane` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1651 | `resume_of_a_lane_closed_while_paused_returns_sub_not_found_sync` | `resume_closed_missing_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1656 | `resume_of_a_lane_closed_while_paused_returns_sub_not_found` | `closed_resume_missing` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1672 | `adapter_and_bridge_are_released_after_drop_sync` | `drop_releases_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/lane_bridge.rs:1677 | `adapter_and_bridge_are_released_after_drop` | `released_after_drop` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:883 | `next_seq_increments_monotonically` | `next_seq_increments` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:895 | `next_seq_is_per_resource_independent` | `seq_resource_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:904 | `current_seq_zero_when_never_allocated` | `seq_unallocated_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:910 | `peer_progress_returns_same_arc_for_same_key` | `progress_same_arc` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:920 | `compensate_truncation_decrements_matching_uri_only` | `matching_uri_decrements` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:937 | `compensate_truncation_saturates_at_zero` | `truncate_saturates_zero` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:946 | `compensate_truncation_zero_dropped_is_noop` | `zero_dropped_noop` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:955 | `format_uri_round_trip` | `uri_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:971 | `parse_uri_rejects_unknown_scheme` | `unknown_scheme_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:977 | `poke_without_waker_is_noop` | `poke_without_waker` | reverted: outcome 'noop' lost | no |
| src/adapters/subscription/legacy.rs:984 | `snapshot_subscribers_empty_when_uri_unknown` | `unknown_uri_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:993 | `next_seq_each_kind_independent` | `seq_kinds_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1003 | `next_seq_each_id_independent` | `seq_ids_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1011 | `current_seq_matches_after_burst_allocations` | `burst_seq_matches` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1020 | `peer_progress_returns_independent_arc_for_different_peers` | `peer_arc_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1032 | `peer_progress_for_same_peer_different_uri_is_independent` | `uri_arc_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1040 | `compensate_truncation_no_progress_does_not_panic` | `truncate_without_progress` | reverted: outcome 'does not panic' lost | no |
| src/adapters/subscription/legacy.rs:1047 | `compensate_truncation_does_not_affect_unrelated_uris` | `truncate_spares_uris` | reverted: 'spares' vague; 'unrelated' lost | no |
| src/adapters/subscription/legacy.rs:1059 | `parse_uri_round_trip_for_shell_command_transfer_session_forward` | `schemes_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1075 | `parse_uri_handles_id_with_no_suffix` | `uri_without_suffix` | reverted: outcome 'handles' lost | no |
| src/adapters/subscription/legacy.rs:1086 | `parse_uri_returns_none_when_separator_missing` | `missing_separator_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1093 | `snapshot_subscribers_returns_empty_clone_for_unknown_uri` | `unknown_uri_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1100 | `poke_with_no_subscribers_is_silent_noop` | `poke_no_subs` | reverted: outcome 'silent noop' lost | no |
| src/adapters/subscription/legacy.rs:1182 | `waker_flush_with_no_pending_bytes_is_silent` | `waker_flush_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1195 | `zero_byte_poke_delivers_once` | `zero_poke_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1207 | `stale_poke_permit_after_a_broadcast_is_silent` | `stale_poke_silent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1219 | `threshold_crossing_during_debounce_yields_one_notification` | `crossing_one_notification` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1232 | `zero_threshold_still_delivers_pending_bytes` | `zero_threshold_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1245 | `force_flush_with_no_pending_bytes_is_silent` | `force_flush_empty` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1254 | `force_flush_delivers_pending_bytes` | `force_flush_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1266 | `force_flush_delivers_a_zero_threshold_write` | `zero_write_flush` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1276 | `keepalive_fires_on_an_idle_resource` | `idle_keepalive_fires` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1286 | `keepalive_clears_a_pending_window` | `keepalive_clears` | reverted: object 'pending window' lost | no |
| src/adapters/subscription/legacy.rs:1302 | `flush_now_is_rate_limited_to_the_cooldown` | `flush_rate_limited` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1330 | `bytes_recorded_during_cooldown_are_delivered_at_the_end` | `cooldown_bytes_delivered` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1341 | `flush_now_with_a_stale_permit_is_silent` | `stale_permit_silent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/legacy.rs:1442 | `gc_calls_the_hexagonal_registry_sync` | `hex_gc_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1447 | `gc_calls_the_hexagonal_registry` | `gc_calls_hex` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1456 | `gc_closes_lanes_of_closed_peers_sync` | `gc_closes_peer_lanes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1461 | `gc_closes_lanes_of_closed_peers` | `closes_peer_lanes` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1515 | `gc_preserves_live_peer_lane_on_shared_uri` | `gc_spares_live` | reverted: 'spares' vague; condition 'shared uri' lost | no |
| src/adapters/subscription/legacy.rs:1585 | `compensate_truncation_reaches_the_hexagonal_cursor_sync` | `reaches_hex_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/legacy.rs:1590 | `compensate_truncation_reaches_the_hexagonal_cursor` | `truncate_reaches_hex` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1499 | `notify_ssh_output_records_payload` | `ssh_output_recorded` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1527 | `next_seq_increments_monotonically` | `next_seq_increments` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1539 | `next_seq_per_kind_independent` | `seq_kinds_independent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1549 | `current_seq_zero_when_never_allocated` | `seq_unallocated_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1555 | `poke_without_subscribers_is_noop` | `poke_without_subs` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1561 | `record_bytes_without_debouncer_is_noop` | `record_without_debouncer` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1569 | `record_bytes_does_not_fire_below_threshold` | `record_below_threshold` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1591 | `record_bytes_fires_at_threshold_boundary` | `fires_at_threshold` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1617 | `flush_bytes_threshold_getter_reports_default` | `flush_threshold_default` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1631 | `compensate_truncation_decrements_matching_uri_only` | `matching_uri_decrements` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1648 | `compensate_truncation_saturates_at_zero` | `truncate_saturates_zero` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1657 | `compensate_truncation_zero_dropped_is_noop` | `zero_dropped_noop` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1666 | `snapshot_subscribers_empty_for_unknown_uri` | `unknown_uri_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1672 | `subscribe_then_snapshot_returns_record` | `subscribe_then_snapshot` | reverted: outcome 'returns record' lost | no |
| src/adapters/subscription/memory_registry.rs:1693 | `unsubscribe_clears_snapshot_and_progress` | `unsubscribe_clears_state` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1717 | `unsubscribe_idempotent_returns_false_on_second_call` | `second_unsubscribe_false` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1762 | `drop_peer_clears_all_uris` | `drop_clears_uris` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1792 | `sweep_peers_drops_only_closed_handles` | `sweep_only_closed` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1826 | `format_uri_round_trip` | `uri_round_trip` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1842 | `parse_uri_rejects_unknown_scheme` | `unknown_scheme_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1850 | `subscribe_synthesises_sub_id_for_legacy_path` | `synthesises_legacy_id` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1873 | `subscribe_known_id_uses_caller_supplied_id` | `caller_id_kept` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1891 | `sub_byte_cursor_is_zero_before_advance` | `cursor_starts_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1899 | `advance_sub_cursor_is_atomic_max` | `advance_keeps_max` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1912 | `compensate_truncation_decrements_sub_progress_index` | `truncate_decrements` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1922 | `compensate_truncation_saturates_sub_cursor_at_zero` | `truncate_saturates_cursor` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1932 | `unsubscribe_clears_sub_progress` | `clears_progress` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:1957 | `sub_id_for_returns_none_when_no_subscription` | `absent_sub_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1964 | `legacy_subscribe_keeps_v4_peer_cursor_path_working` | `legacy_cursor_works` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:1992 | `subscribe_succeeds_at_per_uri_cap` | `subscribe_at_cap` | reverted: outcome 'succeeds' lost | no |
| src/adapters/subscription/memory_registry.rs:2020 | `subscribe_one_over_per_uri_cap_returns_typed_error` | `over_cap_errors` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:2058 | `per_uri_cap_does_not_affect_other_uris` | `uri_cap_isolated` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:2086 | `total_cap_blocks_subscribe_across_uris` | `total_cap_blocks` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:2116 | `unsubscribe_frees_slot_for_next_subscribe` | `unsubscribe_frees_slot` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2158 | `re_subscribe_by_same_peer_does_not_consume_extra_slot` | `resubscribe_keeps_slot` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2187 | `with_caps_zero_clamps_to_one` | `zero_caps_clamp` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:2248 | `ensure_without_a_presence_query_keeps_the_task_sync` | `query_absent_keeps_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2253 | `ensure_without_a_presence_query_keeps_the_task` | `without_query_keeps` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2262 | `peer_unsubscribe_without_a_presence_query_stops_the_task_sync` | `unsubscribe_stops_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2267 | `peer_unsubscribe_without_a_presence_query_stops_the_task` | `unsubscribe_stops` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2286 | `peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs_sync` | `unsubscribe_keeps_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2291 | `peer_unsubscribe_keeps_the_debouncer_a_lane_still_needs` | `unsubscribe_keeps` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2323 | `last_lane_close_stops_the_debouncer_sync` | `last_close_stops_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2328 | `last_lane_close_stops_the_debouncer` | `final_close_stops` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2346 | `ensure_after_the_last_consumer_left_spawns_nothing` | `last_leave_none` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2376 | `every_open_and_close_cycle_leaves_no_task_sync` | `no_task_after_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2381 | `every_open_and_close_cycle_leaves_no_task` | `open_close_none` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2397 | `last_peer_unsubscribe_without_a_lane_stops_the_debouncer_sync` | `final_unsubscribe_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2402 | `last_peer_unsubscribe_without_a_lane_stops_the_debouncer` | `last_unsubscribe_stops` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2421 | `bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup_sync` | `early_bytes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2426 | `bytes_written_before_a_debouncer_exists_are_delivered_by_the_next_wakeup` | `early_bytes_delivered` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2452 | `forward_tail_survives_without_a_task_sync` | `tail_survives_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2457 | `forward_tail_survives_without_a_task` | `tail_survives` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2471 | `registry_is_released_after_the_last_consumer_leaves_sync` | `released_last_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2476 | `registry_is_released_after_the_last_consumer_leaves` | `released_after_last` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2503 | `per_resource_maps_keep_the_sequence_and_tail_after_a_stop_sync` | `state_survives_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2508 | `per_resource_maps_keep_the_sequence_and_tail_after_a_stop` | `state_survives_stop` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2599 | `ensure_racing_stop_never_splits_the_task_from_its_waker_sync` | `stop_keeps_waker_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2604 | `ensure_racing_stop_never_splits_the_task_from_its_waker` | `race_keeps_waker` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2654 | `a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map_sync` | `stop_rebuilds_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2659 | `a_stop_that_holds_the_entry_makes_the_opener_rebuild_every_map` | `stop_rebuilds_maps` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2723 | `concurrent_ensure_spawns_one_task_sync` | `race_one_task_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2728 | `concurrent_ensure_spawns_one_task` | `concurrent_ensure_once` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2805 | `open_racing_last_lane_close_keeps_one_debouncer_sync` | `open_race_keeps_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2810 | `open_racing_last_lane_close_keeps_one_debouncer` | `open_race_keeps` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2819 | `resources_subscribe_racing_last_lane_close_keeps_one_debouncer_sync` | `resources_race_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2824 | `resources_subscribe_racing_last_lane_close_keeps_one_debouncer` | `resources_race` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2862 | `peer_unsubscribe_racing_sub_open_keeps_one_debouncer_sync` | `unsub_race_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:2867 | `peer_unsubscribe_racing_sub_open_keeps_one_debouncer` | `unsub_race` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3048 | `waker_flush_with_no_pending_bytes_is_silent_sync` | `waker_flush_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3053 | `waker_flush_with_no_pending_bytes_is_silent` | `waker_flush_empty` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3076 | `zero_byte_poke_delivers_once_sync` | `zero_poke_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3081 | `zero_byte_poke_delivers_once` | `zero_poke_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3094 | `stale_poke_permit_after_a_broadcast_is_silent_sync` | `stale_poke_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3099 | `stale_poke_permit_after_a_broadcast_is_silent` | `stale_poke_silent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3112 | `threshold_crossing_during_debounce_yields_one_notification_sync` | `one_notification_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3117 | `threshold_crossing_during_debounce_yields_one_notification` | `crossing_one_notification` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3136 | `zero_threshold_still_delivers_pending_bytes_sync` | `zero_threshold_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3141 | `zero_threshold_still_delivers_pending_bytes` | `zero_threshold_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3155 | `force_flush_with_no_pending_bytes_is_silent_sync` | `flush_empty_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3160 | `force_flush_with_no_pending_bytes_is_silent` | `force_flush_empty` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3170 | `force_flush_delivers_pending_bytes_sync` | `flush_delivers_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3175 | `force_flush_delivers_pending_bytes` | `force_flush_delivers` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3188 | `force_flush_delivers_a_zero_threshold_write_sync` | `flush_zero_write_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3193 | `force_flush_delivers_a_zero_threshold_write` | `zero_write_flush` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3204 | `keepalive_fires_on_an_idle_resource_sync` | `idle_keepalive_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3209 | `keepalive_fires_on_an_idle_resource` | `idle_keepalive_fires` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3220 | `keepalive_clears_a_pending_window_sync` | `keepalive_clears_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3225 | `keepalive_clears_a_pending_window` | `keepalive_clears` | reverted: object 'pending window' lost | no |
| src/adapters/subscription/memory_registry.rs:3242 | `flush_now_is_rate_limited_to_the_cooldown_sync` | `rate_limited_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3247 | `flush_now_is_rate_limited_to_the_cooldown` | `flush_rate_limited` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3276 | `bytes_recorded_during_cooldown_are_delivered_at_the_end_sync` | `cooldown_delivers_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3281 | `bytes_recorded_during_cooldown_are_delivered_at_the_end` | `cooldown_bytes_delivered` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3293 | `flush_now_with_a_stale_permit_is_silent_sync` | `stale_permit_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3298 | `flush_now_with_a_stale_permit_is_silent` | `stale_permit_silent` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3371 | `assert_no_resource_state` | `no_resource_state` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3382 | `finish_without_pending_window_inserts_no_gate` | `gate_without_window` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3394 | `double_terminal_is_a_noop_sync` | `double_terminal_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3399 | `double_terminal_is_a_noop` | `double_terminal_noop` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3424 | `terminal_racing_open_leaves_one_live_consumer_sync` | `one_consumer_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3429 | `terminal_racing_open_leaves_one_live_consumer` | `leaves_one_consumer` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3512 | `terminal_racing_close_is_idempotent_sync` | `close_idempotent_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3517 | `terminal_racing_close_is_idempotent` | `race_close_idempotent` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3543 | `resource_end_removes_every_per_resource_map_sync` | `end_removes_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3548 | `resource_end_removes_every_per_resource_map` | `end_removes_maps` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3582 | `post_terminal_read_restarts_at_zero_sync` | `read_restarts_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3587 | `post_terminal_read_restarts_at_zero` | `terminal_read_restarts` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3613 | `sub_close_removes_the_peer_cursor_sync` | `removes_cursor_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3618 | `sub_close_removes_the_peer_cursor` | `close_removes_cursor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/memory_registry.rs:3648 | `terminal_cleanup_holds_no_strong_cycle_sync` | `no_cycle_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/memory_registry.rs:3653 | `terminal_cleanup_holds_no_strong_cycle` | `cleanup_no_cycle` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1195 | `open_lane_returns_unique_sub_ids` | `unique_sub_ids` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1219 | `open_lane_rejects_invalid_regex` | `invalid_regex_rejected` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1239 | `close_lane_then_again_returns_sub_not_found` | `close_twice` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1256 | `list_subs_returns_one_summary_per_lane` | `summary_per_lane` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1282 | `pause_resume_round_trip_sync` | `pause_resume_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1287 | `pause_resume_round_trip` | `pause_resume` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1307 | `inline_lane_counter_tracks_opt_in_and_close_sync` | `inline_opt_in_sync` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1312 | `inline_lane_counter_tracks_opt_in_and_close` | `tracks_opt_in` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1338 | `pause_unknown_sub_returns_sub_not_found` | `pause_not_found` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1348 | `set_filter_hot_reloads_regex` | `filter_hot_reloads` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1368 | `set_filter_rejects_invalid_regex` | `filter_rejects_invalid` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1386 | `replay_unknown_sub_returns_sub_not_found` | `replay_not_found` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1396 | `replay_clamps_to_produced_cursor` | `replay_clamps_cursor` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1421 | `advance_cursor_returns_max_value` | `advance_cursor_max` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1440 | `current_cursor_returns_zero_for_unknown_sub` | `unknown_cursor_zero` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1449 | `open_lane_enforces_max_per_uri` | `enforces_uri_cap` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1482 | `open_lane_enforces_max_total` | `enforces_total_cap` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1506 | `produce_drop_newest_keeps_dropping_when_full` | `newest_dropped_full` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1534 | `produce_snapshot_emits_recovery_when_full` | `snapshot_emits_recovery` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1559 | `produce_records_bytes_sent` | `produce_records_bytes` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1583 | `stats_snapshot_returns_none_for_unknown_sub` | `unknown_stats_none` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1589 | `produce_empties_lanes_for_unknown_uri` | `unknown_uri_lanes` | reverted: outcome 'empties' lost | no |
| src/adapters/subscription/subscriber_lane.rs:1603 | `rx_sink_receives_receiver_on_open` | `sink_gets_receiver` | reverted: cited name restored; citation untouched | no |
| src/adapters/subscription/subscriber_lane.rs:1624 | `filter_passthrough_does_not_record_drop` | `passthrough_no_drop` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1656 | `filter_match_forwards_event` | `filter_forwards_match` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1695 | `passthrough_filter_lets_every_message_through` | `passthrough_passes_all` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1705 | `regex_filter_matches_payload` | `regex_matches_payload` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1712 | `regex_filter_passes_snapshot_and_lagged_unconditionally` | `control_events_pass` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1722 | `invalid_regex_falls_back_to_passthrough_in_constructor` | `bad_regex_defaults` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1731 | `set_returns_invalid_argument_for_bad_regex` | `rejects_bad_regex` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1743 | `set_swaps_active_regex` | `set_swaps_regex` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1751 | `set_back_to_none_re_enables_passthrough` | `set_none_reenables` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1758 | `level_filter_is_passthrough_in_phase_2` | `level_filter_passthrough` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1768 | `non_utf8_payload_forwards_unconditionally` | `non_utf8_forwards` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1775 | `compile_regex_returns_invalid_argument_for_bad_input` | `compile_rejects_bad` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1781 | `compile_regex_accepts_valid_pattern` | `compile_accepts_valid` | reverted: mechanical rule (dropped, reordered or new word) | no |
| src/adapters/subscription/subscriber_lane.rs:1787 | `debug_renders_has_regex_state` | `debug_shows_regex` | reverted: mechanical rule (dropped, reordered or new word) | no |
