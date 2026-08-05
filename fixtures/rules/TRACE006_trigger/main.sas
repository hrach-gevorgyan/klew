/* TRACE006 — the include names a file that belongs in this study and is not
   here. The path is relative, so nobody outside owns it: it was renamed,
   moved, or never committed. SAS stops at this line, so nothing below it
   runs, and the folder still looks complete. */
%include "macros/m_derive_flags.sas";

data adam.adsl;
   set sdtm.dm;
   %derive_flags(inds=sdtm.dm);
run;
