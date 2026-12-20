# Requirements That Cite Other Requirements

**SRS_CITES_IDS_01_001: [** `cites_ids_open` shall open the file as in SRS_CITES_IDS_01_010. **]**

**SRS_CITES_IDS_01_002: [** `cites_ids_close` shall undo what `CITES_IDS_01_001` did. **]**

**SRS_CITES_IDS_01_003: [** `cites_ids_read` shall return 0. **]**

- **SRS_CITES_IDS_01_004: [** Otherwise, `cites_ids_read` shall fail as in `SRS_CITES_IDS_01_011`
  and SRS_OTHER_MODULE_02_040. **]**
