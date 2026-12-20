# Self-Contained Requirements

Each requirement states its behavior in full. IDs outside the requirement text, such as SRS_OLD_MODULE_01_001 in this
line, are not citations.

## self_contained_wait (replaces `SRS_OLD_MODULE_01_002`)

**SRS_SELF_CONTAINED_01_001: [** If `handle` is `NULL`, `self_contained_wait` shall fail and return `MU_FAILURE`. **]**

**SRS_SELF_CONTAINED_01_002: [** `self_contained_wait` shall wait 10_000 ms, then 1_000_000 ms. **]**

**SRS_SELF_CONTAINED_01_003: [** `self_contained_wait` shall call `wait_module_01_002` with `0x10_000`. **]**

- **SRS_SELF_CONTAINED_01_004: [** On success, `self_contained_wait` shall return 0. **]**

  - **SRS_SELF_CONTAINED_01_005: [** `self_contained_wait` shall set `state` to `STATE_WAITING`
    before it returns. **]**

Note: SRS_SELF_CONTAINED_01_004 and SRS_SELF_CONTAINED_01_005 used to be one requirement.
