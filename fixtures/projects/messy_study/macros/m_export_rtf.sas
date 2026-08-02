/*----------------------------------------------------------------------
  m_export_rtf.sas - wraps a report in ODS RTF with study titles.
  The output path is hardcoded via &outpath from mstd_setup.
  ----------------------------------------------------------------------*/

%macro export_rtf(ds=, file=, title2=, orientation=landscape);

   options orientation=&orientation;
   ods listing close;
   ods rtf file="&outpath.\&file..rtf" style=journal;

   title1 "Study &studyid - &compound";
   title2 "&title2";
   footnote1 "Data cutoff: &cutoff";

   proc report data=&ds nowd headline;
   run;

   ods rtf close;
   ods listing;
   title;
   footnote;

%mend export_rtf;
