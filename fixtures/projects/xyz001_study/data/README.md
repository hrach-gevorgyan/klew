# data/

**This repository holds no study data.** Every file here is a placeholder
naming a dataset the code reads or writes, so the libnames in
`config/01_libnames.sas` resolve and the folder shape matches what a real
run produces.

| Library | Where it comes from | Written by |
|---|---|---|
| `RAW` | the EDC extract and the vendor transfers, refreshed at each cut | nobody here — read only |
| `REF` | the standards group: MedDRA, WHODrug, lab ranges, visit windows | nobody here — read only |
| `SDTM` | `programs/sdtm/` | this study |
| `ADAM` | `programs/adam/` | this study |
| `TFL` | `programs/tlf/` | this study |
| `QC` | `qc/` | this study |
| `LIBRARY` | `config/03_formats.sas` | this study |

`RAW` and `REF` are opened `access=readonly`. A production run that can
write to the source data is one bad `data raw.dm;` away from destroying the
thing it was auditing.
