# data/

**This repository holds no study data.** Every file here is a placeholder
naming a dataset the code reads or writes, so the libnames in
`pgm/config/study_setup.sas` resolve and the folder shape matches what a
real run produces.

| Library | Where it comes from | Written by |
|---|---|---|
| `RAW` | the EDC extract, the IWRS randomization feed, the central lab and ECG vendors, and the imaging CRO's BICR transfer | nobody here — read only |
| `SDTM` | `pgm/sdtm/` | this study |
| `ADAM` | `pgm/adam/` | this study |
| `QC` | `pgm/qc/` | this study |

`RAW` is opened `access=readonly` in `study_setup.sas`. A production run
that can write to the source data is one bad `data raw.dm;` away from
destroying the thing it was auditing.
