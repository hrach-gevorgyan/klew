/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 01_libnames.sas
  Purpose  : Every library this study reads or writes, in one place.
  Author   : Statistical Programming
  Created  : 2023-04-11
  ----------------------------------------------------------------------------
  Read-only on everything upstream. A production run that can write to RAW is
  one bad `data raw.dm;` away from destroying the thing it was auditing.
  ----------------------------------------------------------------------------*/

/* Source: the EDC extract, refreshed at each cut. */
libname raw    "&root/data/raw"      access = readonly;

/* Reference data owned by the standards group: MedDRA, WHODrug, lab ranges,
   visit windows. Versioned outside this study. */
libname ref    "&root/data/reference" access = readonly;

/* What this study produces. */
libname sdtm   "&root/data/sdtm";
libname adam   "&root/data/adam";
libname tfl    "&root/data/tfl";

/* QC builds its own copies and never writes to the production libraries. */
libname qc     "&root/data/qc";

/* The submission package. */
libname xport  "&root/output/xpt";

libname library "&root/data/formats";
options fmtsearch = (library work);
