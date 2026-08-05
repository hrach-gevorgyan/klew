/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 02_options.sas
  Purpose  : Output destinations and page setup for every table, listing and
             figure. Included by run_tlf and by any program submitted alone.
  Author   : Statistical Programming
  Created  : 2023-05-02
  ----------------------------------------------------------------------------*/

options nodate nonumber;
options orientation = landscape;
options papersize = letter;
options topmargin = "1.0in" bottommargin = "1.0in"
        leftmargin = "1.0in" rightmargin = "1.0in";

/* Every deliverable is 8-point monospace. The reviewer reads these side by
   side with the CRF, and a proportional font makes columns drift. */
options formchar = "|----|+|---+=|-/\<>*";

ods escapechar = "^";
ods listing close;

/* Titles and footnotes every output carries. The cut label is here so no
   table can be mistaken for one built from an earlier lock. */
title1 j = l "Protocol XYZ001" j = r "Page ^{thispage} of ^{lastpage}";
title2 j = l "&cutlabel (Data Cut &cutdate)";

footnote1 j = l "Source: &_sasprogramfile";
footnote2 j = l "Generated &sysdate9 &systime";
